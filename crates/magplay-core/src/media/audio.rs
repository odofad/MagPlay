//! Decoding one audio stream to `f32` samples at the device's rate (build plan M2.2).
//!
//! Every stream is decoded on its own and keeps every channel: the stream's layout goes into
//! the resampler as it came out, so nothing is downmixed (PLAN §2, item 6). The mixer (M2.4)
//! chooses what is heard. Samples come out planar, one plane per channel, with the position
//! of the first sample counted at the device's rate from the clip's start, so sound and
//! picture can be held in step.

use crate::error::{Error, ErrorCode};
use crate::media::MediaInfo;
use crate::time::Pts;
use ffmpeg_next as ff;
use std::path::Path;

/// How many failed reads in a row end the stream.
const MAX_READ_ERRORS: u32 = 64;

/// A run of samples from one stream: one plane per channel, at the device's rate.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioChunk {
    /// The stream's number among the clip's audio streams, from 0.
    pub stream: u32,
    /// The position of the first sample, counted at the device's rate from the clip's start.
    pub start: u64,
    /// One plane per channel, all of the same length.
    pub planes: Vec<Vec<f32>>,
}

impl AudioChunk {
    /// How many samples each plane holds.
    #[must_use]
    pub fn samples(&self) -> usize {
        self.planes.first().map_or(0, Vec::len)
    }
}

/// Decodes one audio stream of a clip to planar `f32` at a given rate.
pub struct AudioDecoder {
    input: ff::format::context::Input,
    decoder: ff::decoder::Audio,
    resampler: ff::software::resampling::Context,
    index: usize,
    stream: u32,
    time_base: (i64, i64),
    rate: u32,
    /// Where the next output sample falls, once the first decoded frame has set it.
    next_start: Option<u64>,
    skipped: u64,
    flushed: bool,
    drained: bool,
}

impl std::fmt::Debug for AudioDecoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AudioDecoder(stream {} at {} Hz, next sample {:?})", self.stream, self.rate, self.next_start)
    }
}

impl AudioDecoder {
    /// A decoder for audio stream `stream` (its number among the clip's audio streams) of the
    /// file at `path`, giving samples at `rate` Hz.
    ///
    /// # Errors
    ///
    /// `unreadable` if the file, the stream or its decoder cannot be opened; `bad_value` for a
    /// stream the clip does not have.
    pub fn open(path: &Path, info: &MediaInfo, stream: u32, rate: u32) -> Result<Self, Error> {
        super::init();
        let shown = path.display();
        let unreadable = |what: String| Error::new(ErrorCode::Unreadable, what);
        let which = usize::try_from(stream)
            .ok()
            .and_then(|i| info.audio.get(i))
            .ok_or_else(|| Error::new(ErrorCode::BadValue, format!("{shown} has no audio stream {stream}")))?;
        let index = which.index;
        let input = ff::format::input(path).map_err(|e| unreadable(format!("cannot open {shown}: {e}")))?;
        let file_stream = input.stream(index).ok_or_else(|| unreadable(format!("{shown} changed")))?;
        let time_base =
            (i64::from(file_stream.time_base().numerator()), i64::from(file_stream.time_base().denominator()));
        let decoder = ff::codec::context::Context::from_parameters(file_stream.parameters())
            .and_then(|c| c.decoder().audio())
            .map_err(|e| unreadable(format!("no decoder for audio stream {stream} of {shown}: {e}")))?;
        let layout = decoder.channel_layout();
        let resampler = ff::software::resampling::Context::get(
            decoder.format(),
            layout,
            decoder.rate(),
            ff::format::Sample::F32(ff::format::sample::Type::Planar),
            layout,
            rate,
        )
        .map_err(|e| unreadable(format!("cannot resample audio stream {stream} of {shown}: {e}")))?;
        Ok(Self {
            input,
            decoder,
            resampler,
            index,
            stream,
            time_base,
            rate,
            next_start: None,
            skipped: 0,
            flushed: false,
            drained: false,
        })
    }

    /// A decoder like [`Self::open`], started at `seconds` into the clip: the file is seeked
    /// to the last point at or before it from which decoding can start, so the first chunk
    /// comes from a little before `seconds` (the mixer drops what is before its position),
    /// never from the file's start (decoding from the start made every seek's sound late).
    ///
    /// # Errors
    ///
    /// As [`Self::open`]; a file that cannot be seeked is `unreadable`.
    pub fn open_at(path: &Path, info: &MediaInfo, stream: u32, rate: u32, seconds: f64) -> Result<Self, Error> {
        let mut decoder = Self::open(path, info, stream, rate)?;
        if seconds <= 0.0 {
            return Ok(decoder);
        }
        // Half a second before, in AV_TIME_BASE units: AAC needs a frame or two of run-up,
        // and a packet's stamp may be a little after the samples it starts.
        let target = ((seconds - 0.5).max(0.0) * f64::from(ff::ffi::AV_TIME_BASE)).round();
        #[expect(clippy::cast_possible_truncation, reason = "a time in the clip, rounded, fits i64")]
        let target = target as i64;
        decoder.input.seek(target, ..target).map_err(|e| {
            Error::new(ErrorCode::Unreadable, format!("cannot seek {} to {seconds} s: {e}", path.display()))
        })?;
        decoder.decoder.flush();
        Ok(decoder)
    }

    /// How many broken packets and frames were skipped so far.
    #[must_use]
    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    /// The next run of samples, or `None` at the end of the stream.
    ///
    /// # Errors
    ///
    /// `decode_failed` when the resampler refuses the decoded samples.
    pub fn next_chunk(&mut self) -> Result<Option<AudioChunk>, Error> {
        loop {
            let mut decoded = ff::frame::Audio::empty();
            match self.decoder.receive_frame(&mut decoded) {
                Ok(()) => {
                    if let Some(chunk) = self.resample(&decoded)? {
                        return Ok(Some(chunk));
                    }
                }
                Err(ff::Error::Eof) => return self.drain(),
                Err(ff::Error::Other { errno }) if errno == ff::util::error::EAGAIN => self.feed(),
                Err(e) => self.skip(&format!("audio did not decode: {e}")),
            }
        }
    }

    /// Resamples one decoded frame; `None` when the resampler kept it all back.
    fn resample(&mut self, decoded: &ff::frame::Audio) -> Result<Option<AudioChunk>, Error> {
        if self.next_start.is_none() {
            // The first frame places the stream in time; later ones follow on by count.
            let pts = decoded.timestamp().or_else(|| decoded.pts()).map(Pts);
            self.next_start = Some(pts.map_or(0, |p| self.sample_at(p)));
        }
        let mut out = ff::frame::Audio::empty();
        self.resampler.run(decoded, &mut out).map_err(|e| {
            Error::new(ErrorCode::DecodeFailed, format!("resampling audio stream {} failed: {e}", self.stream))
        })?;
        Ok(self.chunk_of(&out))
    }

    /// The resampler's last samples, after the stream's end; then `None`.
    fn drain(&mut self) -> Result<Option<AudioChunk>, Error> {
        if self.drained {
            return Ok(None);
        }
        self.drained = true;
        let mut out = ff::frame::Audio::empty();
        // Flushing can only give what was held back; a refusal here loses nothing of the clip.
        if let Err(e) = self.resampler.flush(&mut out) {
            crate::log_debug!("audio stream {}: nothing more from the resampler: {e}", self.stream);
            return Ok(None);
        }
        Ok(self.chunk_of(&out))
    }

    /// The chunk for a resampled frame; `None` for an empty one.
    fn chunk_of(&mut self, out: &ff::frame::Audio) -> Option<AudioChunk> {
        let samples = out.samples();
        if samples == 0 || out.planes() == 0 {
            return None;
        }
        let planes = (0..out.planes()).map(|i| out.plane::<f32>(i)[..samples].to_vec()).collect();
        let start = self.next_start.unwrap_or(0);
        self.next_start = Some(start.saturating_add(samples as u64));
        Some(AudioChunk { stream: self.stream, start, planes })
    }

    /// The sample at the device's rate that `pts` falls on, rounded to nearest.
    fn sample_at(&self, pts: Pts) -> u64 {
        let (num, den) = self.time_base;
        let scaled = i128::from(pts.0) * i128::from(num) * i128::from(self.rate);
        let den = i128::from(den);
        u64::try_from((scaled + den / 2).div_euclid(den)).unwrap_or(0)
    }

    /// Gives the decoder the next packet of this stream, or tells it the stream has ended.
    fn feed(&mut self) {
        if self.flushed {
            return;
        }
        let mut errors = 0;
        loop {
            let mut packet = ff::Packet::empty();
            match packet.read(&mut self.input) {
                Ok(()) if packet.stream() == self.index => {
                    if let Err(e) = self.decoder.send_packet(&packet) {
                        self.skip(&format!("an audio packet did not decode: {e}"));
                    }
                    return;
                }
                Ok(()) => {}
                Err(ff::Error::Eof) => break,
                Err(e) => {
                    errors += 1;
                    if errors >= MAX_READ_ERRORS {
                        crate::log_warn!("the file stopped reading ({e}); audio stream {} ends here", self.stream);
                        break;
                    }
                }
            }
        }
        self.flushed = true;
        if let Err(e) = self.decoder.send_eof() {
            crate::log_warn!("the audio decoder did not take the end of the stream: {e}");
        }
    }

    fn skip(&mut self, why: &str) {
        self.skipped += 1;
        crate::log_warn!("{why}; skipped ({} so far)", self.skipped);
    }
}

#[cfg(test)]
mod tests;
