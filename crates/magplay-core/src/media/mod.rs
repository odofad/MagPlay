//! Opening a clip and reading what it holds (build plan M1.2): its video stream's size,
//! rate, time base, frame count and colour tags, its timecode tag, and every channel of
//! every audio stream. Files are opened read-only and never written (rulebook §12).
//!
//! FFmpeg's own messages are silenced: standard error carries MagPlay's log only (§9).
//! Every `unsafe` FFmpeg call of this module is in [`sys`].

pub mod audio;
pub mod decode;
mod sys;

use crate::command::event::{AudioChannel, Opened};
use crate::error::{Error, ErrorCode};
use crate::time::{FrameNumber, FrameRate, Pts, TimeBase, Timeline};
use ffmpeg_next as ff;
use std::path::Path;

// §14 allowed: FFmpeg's metadata key for a file's timecode, not the protocol's field.
const TIMECODE_TAG: &str = "timecode";

/// Prepares FFmpeg; safe to call more than once. Silences FFmpeg's own messages.
pub fn init() {
    // ff::init only registers what FFmpeg needs; calling it again does no harm.
    if let Err(e) = ff::init() {
        crate::log_warn!("FFmpeg did not initialise: {e}");
    }
    ff::util::log::set_level(ff::util::log::Level::Quiet);
}

/// The colour matrix a stream's YUV is converted to RGB with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matrix {
    /// BT.601 (SD).
    Bt601,
    /// BT.709 (HD), also used for a stream with no tag (PLAN §3).
    Bt709,
}

/// Whether the stream uses the limited (16–235) or full (0–255) range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Range {
    /// Limited ("TV") range, also used for a stream with no tag.
    Limited,
    /// Full ("PC" or JPEG) range.
    Full,
}

/// Whether the stream said how its colours are meant, or MagPlay chose for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tagged {
    /// The stream carries a colour tag.
    Yes,
    /// No tag: BT.709 limited, as PLAN §3 decides.
    No,
}

/// How a stream's colours are meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour {
    /// The matrix.
    pub matrix: Matrix,
    /// The range.
    pub range: Range,
    /// Whether the stream said so.
    pub tagged: Tagged,
}

/// The video stream.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoInfo {
    /// The stream's index in the file.
    pub index: usize,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// How its frames sit in time.
    pub timeline: Timeline,
    /// How many frames it has.
    pub frames: u64,
    /// FFmpeg's name for its pixel format (`yuv420p`, `yuv420p10le`).
    pub pixel_format: String,
    /// How its colours are meant.
    pub colour: Colour,
}

/// The most audio channels MagPlay plays from one clip. Magvault's D54 writes one mono
/// stream per source channel, and 16 covers every camera format it knows (Sony XAVC MXF and
/// Panasonic P2 allow 16); a clip with more opens with the first 16, never refused (PLAN §11,
/// Magvault's H1, 20 December 2026).
pub const MAX_CHANNELS: usize = 16;

/// One audio stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioInfo {
    /// The stream's index in the file.
    pub index: usize,
    /// How many channels it has.
    pub channels: u32,
    /// FFmpeg's name for its layout (`stereo`, `mono`, `7.1`).
    pub layout_name: String,
}

/// What a clip holds.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaInfo {
    /// The video stream.
    pub video: VideoInfo,
    /// The audio streams, in the file's order.
    pub audio: Vec<AudioInfo>,
    /// Frame 0's timecode from the file's tag, as written there.
    pub timecode: Option<String>,
}

impl MediaInfo {
    /// The clip's length in seconds: its frames at its rate.
    #[must_use]
    pub fn duration_s(&self) -> f64 {
        self.video.timeline.seconds_of(FrameNumber(self.video.frames))
    }

    /// Every channel of every audio stream, in flat order: stream 0's channels, then
    /// stream 1's, and so on (PLAN §2, item 6).
    #[must_use]
    pub fn channels(&self) -> Vec<AudioChannel> {
        let mut audio = Vec::new();
        for (stream, info) in (0u32..).zip(&self.audio) {
            for channel in 0..info.channels {
                audio.push(AudioChannel { stream, channel, layout_name: info.layout_name.clone() });
            }
        }
        audio
    }

    /// The `opened` event for this clip, opened as `path`. At most [`MAX_CHANNELS`] channels
    /// are listed and played; `channels_total` says how many there are.
    #[must_use]
    pub fn opened(&self, path: &str) -> Opened {
        let mut audio = self.channels();
        let channels_total = audio.len();
        if channels_total > MAX_CHANNELS {
            crate::log_warn!("{path}: {channels_total} audio channels; the first {MAX_CHANNELS} are played");
            audio.truncate(MAX_CHANNELS);
        }
        Opened {
            path: path.to_owned(),
            frames: self.video.frames,
            fps: self.video.timeline.rate(),
            duration_s: self.duration_s(),
            width: self.video.width,
            height: self.video.height,
            timecode: self.timecode.clone(),
            audio,
            channels_total,
        }
    }
}

/// Reads what the clip at `path` holds.
///
/// # Errors
///
/// `not_found` when there is no such file; `unreadable` when it cannot be read or is not
/// media FFmpeg can open; `no_video` when it has no video stream.
pub fn probe(path: &Path) -> Result<MediaInfo, Error> {
    init();
    let shown = path.display();
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(Error::new(ErrorCode::NotFound, format!("no file {shown}")));
        }
        Err(e) => return Err(Error::new(ErrorCode::Unreadable, format!("cannot read {shown}: {e}"))),
        Ok(m) if !m.is_file() => return Err(Error::new(ErrorCode::Unreadable, format!("not a file: {shown}"))),
        Ok(_) => {}
    }
    let input =
        ff::format::input(path).map_err(|e| Error::new(ErrorCode::Unreadable, format!("cannot open {shown}: {e}")))?;
    let stream = input
        .streams()
        .best(ff::media::Type::Video)
        .ok_or_else(|| Error::new(ErrorCode::NoVideo, format!("no video in {shown}")))?;
    let video = video_info(&stream).map_err(|e| Error::new(e.code(), format!("{shown}: {}", e.message())))?;
    let timecode = stream
        .metadata()
        .get(TIMECODE_TAG)
        .map(str::to_owned)
        .or_else(|| input.metadata().get(TIMECODE_TAG).map(str::to_owned));
    let mut audio = Vec::new();
    for s in input.streams().filter(|s| s.parameters().medium() == ff::media::Type::Audio) {
        audio.push(audio_info(&s).map_err(|e| Error::new(e.code(), format!("{shown}: {}", e.message())))?);
    }
    Ok(MediaInfo { video, audio, timecode })
}

fn unreadable(what: &str) -> Error {
    Error::new(ErrorCode::Unreadable, what)
}

/// How many frames a stream has: the index's count, or, when it gives none, the frames in
/// the stream's duration, rounded to nearest.
fn frame_count(timeline: &Timeline, start: Pts, counted: i64, duration: i64) -> Result<u64, Error> {
    match u64::try_from(counted) {
        Ok(n) if n > 0 => Ok(n),
        _ => timeline
            .frame_nearest(Pts(start.0.saturating_add(duration.max(0))))
            .map(|f| f.0)
            .ok_or_else(|| unreadable("the video's length cannot be worked out")),
    }
}

fn rational(r: ff::Rational) -> Option<(u32, u32)> {
    Some((u32::try_from(r.numerator()).ok()?, u32::try_from(r.denominator()).ok()?))
}

fn video_info(stream: &ff::format::stream::Stream<'_>) -> Result<VideoInfo, Error> {
    let context = ff::codec::context::Context::from_parameters(stream.parameters())
        .map_err(|e| unreadable(&format!("the video stream's parameters: {e}")))?;
    let decoder = context.decoder().video().map_err(|e| unreadable(&format!("no decoder for the video: {e}")))?;
    let rate = [stream.avg_frame_rate(), stream.rate()]
        .into_iter()
        .find_map(|r| rational(r).and_then(|(n, d)| FrameRate::new(n, d)))
        .ok_or_else(|| unreadable("the video has no frame rate"))?;
    let time_base = rational(stream.time_base())
        .and_then(|(n, d)| TimeBase::new(n, d))
        .ok_or_else(|| unreadable("the video has no time base"))?;
    // FFmpeg's "no value" is i64::MIN: then frame 0 is at 0.
    let start = Pts(if stream.start_time() == i64::MIN { 0 } else { stream.start_time() });
    let timeline = Timeline::new(start, rate, time_base);
    let frames = frame_count(&timeline, start, stream.frames(), stream.duration())?;
    Ok(VideoInfo {
        index: stream.index(),
        width: decoder.width(),
        height: decoder.height(),
        timeline,
        frames,
        pixel_format: decoder.format().descriptor().map_or_else(String::new, |d| d.name().to_owned()),
        colour: colour_of(&decoder),
    })
}

/// The stream's colour tags, with PLAN §3's choice (BT.709 limited) where it has none.
fn colour_of(decoder: &ff::decoder::Video) -> Colour {
    use ff::color::{Range as R, Space as S};
    let matrix = match decoder.color_space() {
        S::BT470BG | S::SMPTE170M => Some(Matrix::Bt601),
        S::BT709 => Some(Matrix::Bt709),
        _ => None,
    };
    let full_format = matches!(decoder.format(), ff::format::Pixel::YUVJ420P | ff::format::Pixel::YUVJ422P);
    let range = match decoder.color_range() {
        R::JPEG => Some(Range::Full),
        R::MPEG => Some(Range::Limited),
        _ if full_format => Some(Range::Full),
        _ => None,
    };
    let tagged = if matrix.is_some() || range.is_some() { Tagged::Yes } else { Tagged::No };
    Colour { matrix: matrix.unwrap_or(Matrix::Bt709), range: range.unwrap_or(Range::Limited), tagged }
}

fn audio_info(stream: &ff::format::stream::Stream<'_>) -> Result<AudioInfo, Error> {
    let context = ff::codec::context::Context::from_parameters(stream.parameters())
        .map_err(|e| unreadable(&format!("audio stream {}'s parameters: {e}", stream.index())))?;
    let decoder = context
        .decoder()
        .audio()
        .map_err(|e| unreadable(&format!("no decoder for audio stream {}: {e}", stream.index())))?;
    let layout = decoder.channel_layout();
    Ok(AudioInfo {
        index: stream.index(),
        channels: u32::from(decoder.channels()),
        layout_name: sys::layout_name(&layout),
    })
}

#[cfg(test)]
mod tests;
