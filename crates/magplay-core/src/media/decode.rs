//! Decoding a clip's video (build plan M1.3): frames in presentation order, each with its
//! frame number worked out from its time stamp, never by counting (rulebook §16).
//!
//! A frame keeps FFmpeg's decoded picture and is moved, never copied (rulebook §5); the
//! window reads its planes through [`VideoFrame::plane`] without depending on FFmpeg.
//! A broken packet or frame is skipped, logged and counted. Packets are read here rather
//! than with `ffmpeg-next`'s packet iterator, which retries a failing read for ever: a file
//! that keeps failing to read ends the stream instead of hanging the decoder.
//!
//! [`spawn`] runs a decoder on its own thread, sending frames through a bounded queue
//! (rulebook §17). Dropping the receiver stops the thread.

use super::MediaInfo;
use crate::error::{Error, ErrorCode};
use crate::time::{FrameNumber, Pts, Timeline};
use ffmpeg_next as ff;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};

/// How many failed reads in a row end the stream.
const MAX_READ_ERRORS: u32 = 64;

/// How a frame's picture is laid out: YUV 4:2:0 in three planes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelLayout {
    /// 8 bits a sample.
    Yuv420,
    /// 10 bits a sample, in 16-bit little-endian words.
    Yuv420Ten,
}

impl PixelLayout {
    fn of(format: ff::format::Pixel) -> Option<Self> {
        use ff::format::Pixel as P;
        match format {
            P::YUV420P | P::YUVJ420P => Some(Self::Yuv420),
            P::YUV420P10LE => Some(Self::Yuv420Ten),
            _ => None,
        }
    }
}

/// One plane of a frame's picture.
#[derive(Debug, Clone, Copy)]
pub struct Plane<'a> {
    /// The samples, row after row, `stride` bytes apart.
    pub data: &'a [u8],
    /// Bytes from one row's start to the next.
    pub stride: usize,
    /// Samples in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
}

/// A decoded frame: its number, its time stamp and its picture.
pub struct VideoFrame {
    number: FrameNumber,
    pts: Pts,
    layout: PixelLayout,
    picture: ff::frame::Video,
}

impl VideoFrame {
    /// The frame's number, from its time stamp.
    #[must_use]
    pub fn number(&self) -> FrameNumber {
        self.number
    }

    /// The frame's time stamp in its stream's time base.
    #[must_use]
    pub fn pts(&self) -> Pts {
        self.pts
    }

    /// How the picture is laid out.
    #[must_use]
    pub fn layout(&self) -> PixelLayout {
        self.layout
    }

    /// The picture's width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.picture.width()
    }

    /// The picture's height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.picture.height()
    }

    /// The bytes the picture takes in memory: every plane's rows at their stride.
    #[must_use]
    pub fn bytes(&self) -> usize {
        (0..3).filter_map(|i| self.plane(i)).map(|p| p.stride * usize::try_from(p.height).unwrap_or(0)).sum()
    }

    /// Plane `index`: 0 is Y, 1 is U, 2 is V. `None` past the third.
    #[must_use]
    pub fn plane(&self, index: usize) -> Option<Plane<'_>> {
        (index < 3 && index < self.picture.planes()).then(|| Plane {
            data: self.picture.data(index),
            stride: self.picture.stride(index),
            width: self.picture.plane_width(index),
            height: self.picture.plane_height(index),
        })
    }
}

impl std::fmt::Debug for VideoFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VideoFrame({:?} at {:?}, {:?})", self.number, self.pts, self.layout)
    }
}

/// Decodes a clip's video stream, frame by frame.
pub struct VideoDecoder {
    input: ff::format::context::Input,
    decoder: ff::decoder::Video,
    index: usize,
    timeline: Timeline,
    skipped: u64,
    flushed: bool,
    /// Frames before this one are decoded and dropped: the run-up from a keyframe.
    first_wanted: FrameNumber,
    /// After this frame the stream is at its end for the caller: a group of pictures
    /// decoded whole for reverse play (build plan M4.1).
    last_wanted: Option<FrameNumber>,
}

/// Threads a decoder uses for frames at once, unless `MAGPLAY_DECODE_THREADS` says: 0 is
/// FFmpeg's choice, one a core. The threads cost a little CPU at 1× and keep a seek quick
/// inside a long group of pictures too, whatever file the host opens.
const DECODE_THREADS: usize = 0;

/// The most `MAGPLAY_DECODE_THREADS` may ask for: FFmpeg's own cap for its choice. Every
/// thread holds a frame and a decoder state, so a stray value must not be able to take
/// the machine's memory.
const MOST_DECODE_THREADS: usize = 16;

/// The thread count to use: the environment's within its bounds, else the default, with a
/// warning for a value that will not do.
fn decode_threads() -> usize {
    let Some(text) = std::env::var("MAGPLAY_DECODE_THREADS").ok() else { return DECODE_THREADS };
    match text.parse::<usize>() {
        Ok(n) if n <= MOST_DECODE_THREADS => n,
        _ => {
            crate::log_warn!("MAGPLAY_DECODE_THREADS={text:?} is not 0 to {MOST_DECODE_THREADS}: not used");
            DECODE_THREADS
        }
    }
}

/// Which frames a decoder opened at a frame gives (build plan M3.1, M4.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    /// The frame and every one after it: the run-up from the keyframe is dropped.
    From,
    /// The keyframe at or before the frame through the frame itself, then the end: the
    /// group of pictures the frame is in, for playing backwards out of the cache.
    GopThrough,
}

impl VideoDecoder {
    /// A decoder for the video stream `info` describes, in the file at `path`.
    ///
    /// # Errors
    ///
    /// `unreadable` if the file or its video decoder cannot be opened.
    pub fn open(path: &Path, info: &MediaInfo) -> Result<Self, Error> {
        super::init();
        let shown = path.display();
        let input = ff::format::input(path)
            .map_err(|e| Error::new(ErrorCode::Unreadable, format!("cannot open {shown}: {e}")))?;
        let index = info.video.index;
        let stream =
            input.stream(index).ok_or_else(|| Error::new(ErrorCode::Unreadable, format!("{shown} changed")))?;
        let mut context = ff::codec::context::Context::from_parameters(stream.parameters())
            .map_err(|e| Error::new(ErrorCode::Unreadable, format!("no video decoder for {shown}: {e}")))?;
        // Frames decoded on several threads at once (FFmpeg's frame threading): the run-up
        // to a seek inside a long GOP is decoded as many times faster as there are
        // threads. The first frame comes a few frames' decoding later, which the feed's
        // lead covers.
        let threads = decode_threads();
        context.set_threading(ff::codec::threading::Config { kind: ff::codec::threading::Type::Frame, count: threads });
        let decoder = context
            .decoder()
            .video()
            .map_err(|e| Error::new(ErrorCode::Unreadable, format!("no video decoder for {shown}: {e}")))?;
        Ok(Self {
            input,
            decoder,
            index,
            timeline: info.video.timeline,
            skipped: 0,
            flushed: false,
            first_wanted: FrameNumber(0),
            last_wanted: None,
        })
    }

    /// A decoder like [`Self::open`] whose first frame is `frame` (or the last frame, for one
    /// past the end): the file is seeked to the keyframe at or before it and the frames
    /// between are decoded and dropped (PLAN §3). Frame 0 is the file's start, with no seek.
    ///
    /// # Errors
    ///
    /// As [`Self::open`]; a file that cannot be seeked is `unreadable`.
    pub fn open_at(path: &Path, info: &MediaInfo, frame: FrameNumber) -> Result<Self, Error> {
        Self::open_span(path, info, frame, Span::From)
    }

    /// A decoder giving `span` around `frame`: from it on ([`Self::open_at`]), or its group
    /// of pictures through it.
    ///
    /// # Errors
    ///
    /// As [`Self::open_at`].
    pub fn open_span(path: &Path, info: &MediaInfo, frame: FrameNumber, span: Span) -> Result<Self, Error> {
        let mut decoder = Self::open(path, info)?;
        let frame = FrameNumber(frame.0.min(info.video.frames.saturating_sub(1)));
        if span == Span::GopThrough {
            decoder.last_wanted = Some(frame);
        }
        if frame.0 == 0 {
            return Ok(decoder);
        }
        let Some(pts) = decoder.timeline.pts_of(frame) else {
            return Err(Error::new(ErrorCode::BadValue, format!("frame {} has no time in this clip", frame.0)));
        };
        super::sys::seek_stream_to_keyframe_before(&mut decoder.input, decoder.index, pts.0).map_err(|e| {
            Error::new(ErrorCode::Unreadable, format!("cannot seek {} to frame {}: {e}", path.display(), frame.0))
        })?;
        decoder.decoder.flush();
        if span == Span::From {
            decoder.first_wanted = frame;
        }
        Ok(decoder)
    }

    /// How many broken packets and frames were skipped so far.
    #[must_use]
    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    /// The next frame in presentation order, or `None` at the end of the stream. After
    /// [`Self::open_at`], the first is the frame asked for (or the next one there is).
    ///
    /// # Errors
    ///
    /// `decode_failed` for a picture MagPlay cannot show (not YUV 4:2:0, 8 or 10 bits).
    pub fn next_frame(&mut self) -> Result<Option<VideoFrame>, Error> {
        let mut picture = ff::frame::Video::empty();
        if self.last_wanted.is_some_and(|last| last == FrameNumber(u64::MAX)) {
            return Ok(None);
        }
        loop {
            match self.decoder.receive_frame(&mut picture) {
                Ok(()) => {
                    if let Some(frame) = self.frame_of(picture)? {
                        if self.last_wanted.is_some_and(|last| frame.number() >= last) {
                            // The group's last frame wanted: the end for the caller after it.
                            self.last_wanted = Some(FrameNumber(u64::MAX));
                            return Ok(Some(frame));
                        }
                        if frame.number() >= self.first_wanted {
                            return Ok(Some(frame));
                        }
                        // The run-up from the keyframe: decoded, not given.
                    }
                    picture = ff::frame::Video::empty();
                    continue;
                }
                Err(ff::Error::Eof) => return Ok(None),
                Err(ff::Error::Other { errno }) if errno == ff::util::error::EAGAIN => {}
                Err(e) => self.skip(&format!("a frame did not decode: {e}")),
            }
            self.feed();
        }
    }

    /// Gives the decoder the next video packet, or tells it the stream has ended.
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
                        self.skip(&format!("a packet did not decode: {e}"));
                    }
                    return;
                }
                Ok(()) => {}
                Err(ff::Error::Eof) => break,
                Err(e) => {
                    errors += 1;
                    if errors >= MAX_READ_ERRORS {
                        crate::log_warn!("the file stopped reading ({e}); the stream ends here");
                        break;
                    }
                }
            }
        }
        self.flushed = true;
        if let Err(e) = self.decoder.send_eof() {
            crate::log_warn!("the decoder did not take the end of the stream: {e}");
        }
    }

    fn skip(&mut self, why: &str) {
        self.skipped += 1;
        crate::log_warn!("{why}; skipped ({} so far)", self.skipped);
    }

    /// The frame for a decoded picture; `None` for a picture before frame 0 or with no time.
    fn frame_of(&mut self, picture: ff::frame::Video) -> Result<Option<VideoFrame>, Error> {
        let layout = PixelLayout::of(picture.format()).ok_or_else(|| {
            Error::new(ErrorCode::DecodeFailed, format!("cannot show pictures in {:?}", picture.format()))
        })?;
        let Some(pts) = picture.timestamp().or_else(|| picture.pts()).map(Pts) else {
            self.skip("a frame has no time stamp");
            return Ok(None);
        };
        let Some(number) = self.timeline.frame_nearest(pts) else {
            crate::log_debug!("a frame at {pts:?} is before frame 0; left out");
            return Ok(None);
        };
        Ok(Some(VideoFrame { number, pts, layout, picture }))
    }
}

/// What the decode thread sends.
#[derive(Debug)]
pub enum Decoded {
    /// The next frame.
    Frame(VideoFrame),
    /// The stream ended; this many broken packets and frames were skipped.
    End {
        /// How many were skipped.
        skipped: u64,
    },
    /// Decoding stopped on an error.
    Failed(Error),
}

/// Decodes `path`'s video from frame `from` on a thread named `decode`, sending at most `capacity` frames
/// ahead. Dropping the receiver stops the thread. The file is opened on that thread too, so
/// the caller never waits for it: a file or a decoder that cannot be opened is
/// [`Decoded::Failed`], `unreadable`.
///
/// # Errors
///
/// `decode_failed` if the thread cannot be started.
pub fn spawn(path: PathBuf, info: &MediaInfo, from: FrameNumber, capacity: usize) -> Result<Receiver<Decoded>, Error> {
    spawn_span(path, info, from, Span::From, capacity)
}

/// As [`spawn`], for `span` around `from`.
///
/// # Errors
///
/// As [`spawn`].
pub fn spawn_span(
    path: PathBuf,
    info: &MediaInfo,
    from: FrameNumber,
    span: Span,
    capacity: usize,
) -> Result<Receiver<Decoded>, Error> {
    let info = info.clone();
    let (sender, receiver) = mpsc::sync_channel(capacity);
    std::thread::Builder::new()
        .name("decode".into())
        .spawn(move || match VideoDecoder::open_span(&path, &info, from, span) {
            Ok(decoder) => run(decoder, &sender),
            // The receiver may be gone by now: nobody is waiting for the news then.
            Err(e) => drop(sender.send(Decoded::Failed(e))),
        })
        .map_err(|e| Error::new(ErrorCode::DecodeFailed, format!("cannot start the decode thread: {e}")))?;
    Ok(receiver)
}

/// The decode thread: frames until the end, an error, or a dropped receiver.
fn run(mut decoder: VideoDecoder, sender: &SyncSender<Decoded>) {
    loop {
        let message = match decoder.next_frame() {
            Ok(Some(frame)) => Decoded::Frame(frame),
            Ok(None) => Decoded::End { skipped: decoder.skipped() },
            Err(e) => Decoded::Failed(e),
        };
        let last = !matches!(message, Decoded::Frame(_));
        if sender.send(message).is_err() || last {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
