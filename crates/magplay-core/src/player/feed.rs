//! From the frame due to the frame to show (build plan M1.9).
//!
//! The player says which frame is due; the feed takes decoded frames in order and hands
//! out the newest one that is due, once. At 1×, while decoding keeps up, that is every frame
//! once, none skipped and none repeated. When decoding falls behind, the picture waits for
//! the frame due and shows it as soon as it arrives; frames already late are passed over.
//! When the frame due goes back, or jumps far ahead, decoding starts again from the keyframe
//! before it (a seek, PLAN §3).
//!
//! Playing backwards (build plan M4.1), frames come out of the cache; when it runs out, the
//! group of pictures the frame due is in is decoded whole into the cache, and the frames
//! that went by meanwhile are passed over (PLAN §2: reverse may show fewer frames). While
//! the cache serves one group, the group before it is decoded ahead when the cache has
//! room for it, so a steady reverse never waits at a group's edge (each wait was four to
//! five frames on a real screen, once a second).

use crate::error::{Error, ErrorCode};
use crate::media::decode::{self, Decoded, Span, VideoDecoder, VideoFrame};
use crate::media::MediaInfo;
use crate::player::cache::{self, FrameCache};
use crate::time::FrameNumber;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

/// Frames decoded ahead of the one shown.
pub const AHEAD: usize = 8;

/// What a source of decoded frames has now.
#[derive(Debug)]
pub enum Polled {
    /// The next frame.
    Frame(VideoFrame),
    /// None yet: decoding is behind.
    NotYet,
    /// No more: the stream ended.
    Done,
    /// No more: decoding failed, and the host is to be told (PLAN §11, Magvault's H5).
    Failed(Error),
}

/// Decoded frames, in order.
pub trait FrameSource: Send {
    /// The next frame, without waiting.
    fn poll(&mut self) -> Polled;
}

impl FrameSource for Receiver<Decoded> {
    fn poll(&mut self) -> Polled {
        match self.try_recv() {
            Ok(Decoded::Frame(frame)) => Polled::Frame(frame),
            Ok(Decoded::End { skipped }) => {
                if skipped > 0 {
                    crate::log_warn!("{skipped} broken packets or frames were skipped");
                }
                Polled::Done
            }
            Ok(Decoded::Failed(e)) => Polled::Failed(e),
            Err(TryRecvError::Empty) => Polled::NotYet,
            // The decode thread always sends End or Failed last; ending without either is a
            // failure too (design philosophy §9: no thread dies silently).
            Err(TryRecvError::Disconnected) => {
                Polled::Failed(Error::new(ErrorCode::DecodeFailed, "the decode thread ended without a word"))
            }
        }
    }
}

/// Decoding on this thread: every frame is ready when asked for. For tests and tools.
impl FrameSource for VideoDecoder {
    fn poll(&mut self) -> Polled {
        match self.next_frame() {
            Ok(Some(frame)) => Polled::Frame(frame),
            Ok(None) => Polled::Done,
            Err(e) => Polled::Failed(e),
        }
    }
}

/// The source after decoding could not start: no frames.
struct NoFrames;

impl FrameSource for NoFrames {
    fn poll(&mut self) -> Polled {
        Polled::Done
    }
}

/// Starts a source for a span around the frame given: from it on (the keyframe before is
/// decoded and dropped on the way), or its group of pictures through it.
pub type Opener = Box<dyn FnMut(FrameNumber, Span) -> Result<Box<dyn FrameSource>, Error> + Send>;

/// Which way the frame due moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Frames come in order from the source.
    Forward,
    /// Frames come out of the cache, a group of pictures at a time.
    Back,
}

/// Further ahead than this, a seek is cheaper than decoding through: about a Magvault
/// proxy's keyframe interval (one second, 24 to 60 frames).
const DECODE_THROUGH: u64 = 48;

/// The frames to show, from a source the feed can start again.
pub struct FrameFeed {
    open: Opener,
    source: Option<Box<dyn FrameSource>>,
    /// The first frame decoded that was not yet due.
    held: Option<Arc<VideoFrame>>,
    /// The newest frame before the one due, kept until the one due comes or cannot.
    best: Option<Arc<VideoFrame>>,
    /// The number of the frame last handed out.
    shown: Option<FrameNumber>,
    /// A failure not yet passed on to the host.
    failure: Option<Error>,
    /// How many frames the clip says it has, when known: a stream that ends before its last
    /// frame is a failure to say.
    expected: Option<u64>,
    /// The number of the last frame the source gave.
    last_decoded: Option<FrameNumber>,
    /// The frame the source was started at, until it has ended.
    started_at: Option<FrameNumber>,
    /// Frames seen, around the position: a step back inside it decodes nothing.
    cache: FrameCache,
    direction: Direction,
    /// The frame last asked for, whether it came or not.
    asked: Option<FrameNumber>,
    /// Playing backwards: the group of pictures being decoded into the cache, through the
    /// frame it was asked for.
    group: Option<Group>,
    /// Playing backwards: the first frame and the bytes of the last group decoded whole,
    /// from which the group before it is decoded ahead.
    last_group: Option<(FrameNumber, usize)>,
}

/// One poll of a group: as [`Polled`], the frame shared and in the cache.
enum Got {
    Frame(Arc<VideoFrame>),
    NotYet,
    Done,
    Failed(Error),
}

/// A group of pictures being decoded into the cache, backwards.
struct Group {
    /// The frame it was asked for: its last.
    through: FrameNumber,
    source: Box<dyn FrameSource>,
    /// The lowest frame decoded so far: the keyframe, once the group has ended.
    first: Option<FrameNumber>,
    /// The bytes of its frames so far.
    bytes: usize,
}

impl FrameFeed {
    /// A feed of `path`'s frames, decoded on the `decode` thread.
    #[must_use]
    pub fn decoding(path: PathBuf, info: MediaInfo) -> Self {
        let expected = info.video.frames;
        let mut feed = Self::new(Box::new(move |from, span| {
            Ok(Box::new(decode::spawn_span(path.clone(), &info, from, span, AHEAD)?) as Box<dyn FrameSource>)
        }));
        feed.expected = Some(expected);
        feed
    }

    /// A feed from the sources `open` starts.
    #[must_use]
    pub fn new(open: Opener) -> Self {
        Self {
            open,
            source: None,
            held: None,
            best: None,
            shown: None,
            failure: None,
            expected: None,
            last_decoded: None,
            started_at: None,
            cache: FrameCache::new(cache::DEFAULT_BYTES),
            direction: Direction::Forward,
            asked: None,
            group: None,
            last_group: None,
        }
    }

    /// Which way the frame due moves from now on. Turning back drops the source in hand
    /// (its frames are in the cache); turning forward starts one at the next frame due.
    pub fn set_direction(&mut self, direction: Direction) {
        if direction == self.direction {
            return;
        }
        self.direction = direction;
        self.source = None;
        self.held = None;
        self.best = None;
        self.last_decoded = None;
        self.started_at = None;
        self.group = None;
        self.last_group = None;
    }

    /// Playing backwards: the frame due out of the cache, or `None` while its group of
    /// pictures is being decoded. A group is decoded whole, through the frame that asked
    /// for it; the frames due meanwhile are passed over, and the next one asked for that the
    /// group does not hold starts the group before. Out of the cache, the group before the
    /// last one decoded is started ahead when the cache has room for one of that size, and
    /// what it has decoded so far is taken in.
    fn take_due_back(&mut self, due: FrameNumber) -> Option<Arc<VideoFrame>> {
        if let Some(frame) = self.cache.get(due) {
            self.shown = Some(due);
            self.decode_ahead_back(due);
            return Some(frame);
        }
        // A group being decoded through a frame at or after `due` may hold it: wait for
        // it. One through an earlier frame cannot; nor can one that turns out to start
        // after `due`, or to have ended without it: then the group through `due` is started,
        // once.
        let holds_due = self.group.as_ref().is_some_and(|g| g.through >= due);
        let mut started = !holds_due;
        if started {
            self.start_group(due);
        }
        loop {
            match self.poll_group(due) {
                Some(Got::Frame(frame)) => {
                    let number = frame.number();
                    if number == due {
                        // The group goes on being decoded on later calls only if asked.
                        self.shown = Some(due);
                        return Some(frame);
                    }
                    if number < due {
                        continue;
                    }
                }
                Some(Got::NotYet) | None => return None,
                Some(Got::Done) => {}
                Some(Got::Failed(e)) => {
                    crate::log_warn!("decoding stopped: {}", e.message());
                    self.failure = Some(e);
                    self.group = None;
                    return None;
                }
            }
            // The group does not hold `due`: the one through it does.
            self.group = None;
            if started {
                return None;
            }
            started = true;
            self.start_group(due);
        }
    }

    /// One poll of the group being decoded: its frame goes into the cache (kept around
    /// `due`) and comes back; when the group has ended, what it was is kept for decoding
    /// ahead. `None` with no group.
    fn poll_group(&mut self, due: FrameNumber) -> Option<Got> {
        let group = self.group.as_mut()?;
        Some(match group.source.poll() {
            Polled::Frame(frame) => {
                let frame = Arc::new(frame);
                group.first = Some(group.first.map_or(frame.number(), |f| f.min(frame.number())));
                group.bytes += frame.bytes();
                self.cache.insert(&frame, due);
                Got::Frame(frame)
            }
            Polled::Done => {
                if let Some(first) = group.first {
                    self.last_group = Some((first, group.bytes));
                }
                Got::Done
            }
            Polled::NotYet => Got::NotYet,
            Polled::Failed(e) => Got::Failed(e),
        })
    }

    /// Out of the cache: takes in what the group being decoded ahead has, and when none is,
    /// starts the group before the last one decoded, if there is one and the cache has
    /// room for a group of that size without dropping what it serves.
    fn decode_ahead_back(&mut self, due: FrameNumber) {
        if self.group.is_some() {
            loop {
                match self.poll_group(due) {
                    Some(Got::Frame(_)) => {}
                    Some(Got::NotYet) => return,
                    Some(Got::Done | Got::Failed(_)) | None => break,
                }
            }
            self.group = None;
            return;
        }
        let Some((first, bytes)) = self.last_group.take() else { return };
        if first.0 > 0 && first.0 - 1 < due.0 && self.cache.room() >= bytes {
            self.start_group(FrameNumber(first.0 - 1));
        }
    }

    /// Starts decoding the group of pictures through `through` into the cache.
    fn start_group(&mut self, through: FrameNumber) {
        self.group = match (self.open)(through, Span::GopThrough) {
            Ok(source) => Some(Group { through, source, first: None, bytes: 0 }),
            Err(e) => {
                crate::log_warn!("cannot start decoding the clip: {}", e.message());
                self.failure = Some(e);
                None
            }
        };
    }

    /// The frame to show for `due`, once: the frame due, or the newest before it when the one
    /// due does not exist. `None` while it has not been decoded yet, or once handed out.
    pub fn take_due(&mut self, due: FrameNumber) -> Option<Arc<VideoFrame>> {
        self.asked = Some(due);
        if self.shown == Some(due) {
            return None;
        }
        if self.direction == Direction::Back {
            return self.take_due_back(due);
        }
        if let Some(frame) = self.cached_frame(due) {
            return Some(frame);
        }
        self.start_if_needed(due);
        // Take frames up to the one due. An earlier frame is shown only once it is clear the
        // one due will not come: a later frame came, or the stream ended. Until then the
        // best so far is kept, so opening at frame N never flashes frame 0 first.
        let mut settled = false;
        loop {
            if let Some(frame) = self.held.take() {
                if frame.number() > due {
                    self.held = Some(frame);
                    settled = true;
                    break;
                }
                let exact = frame.number() == due;
                self.best = Some(frame);
                if exact {
                    settled = true;
                    break;
                }
            }
            match self.source.as_mut().map_or(Polled::Done, |s| s.poll()) {
                Polled::Frame(frame) => {
                    let frame = Arc::new(frame);
                    self.last_decoded = Some(frame.number());
                    self.cache.insert(&frame, due);
                    self.held = Some(frame);
                }
                Polled::NotYet => break,
                Polled::Done => {
                    self.ended(None);
                    settled = true;
                    break;
                }
                Polled::Failed(e) => {
                    self.ended(Some(e));
                    settled = true;
                    break;
                }
            }
        }
        if !settled {
            return None;
        }
        let frame = self.best.take()?;
        self.shown = Some(frame.number());
        Some(frame)
    }

    /// The source gave its last: what was decoded is all there is. A stream that ends before
    /// the clip's last frame is a failure too, said in a person's words.
    fn ended(&mut self, failed: Option<Error>) {
        if self.started_at.is_none() && failed.is_none() {
            // The source had ended already and was asked again: nothing new to say.
            return;
        }
        let started_at = self.started_at.take();
        let short = || {
            let expected = self.expected?;
            let message = match (self.last_decoded, started_at) {
                (Some(last), _) if last.0.checked_add(1)? < expected => {
                    format!("the file ends at frame {}, before its last frame ({})", last.0, expected - 1)
                }
                (None, Some(from)) => format!("the file gives no frame at {}; it may end before", from.0),
                _ => return None,
            };
            Some(Error::new(ErrorCode::DecodeFailed, message))
        };
        if let Some(e) = failed.or_else(short) {
            crate::log_warn!("decoding stopped: {}", e.message());
            self.failure = Some(e);
        }
        // Not polled again: a decode thread that has sent its last ends, and its channel
        // would then read as closed. Said once: the frames seen are forgotten with it.
        self.source = Some(Box::new(NoFrames));
        self.last_decoded = None;
    }

    /// A decoding failure not passed on yet, once: for the host's `decode_failed`.
    pub fn take_failure(&mut self) -> Option<Error> {
        self.failure.take()
    }

    /// The frame due from the cache, when the source has already given it (a step back, or
    /// a step forward over frames already seen); handed out once.
    fn cached_frame(&mut self, due: FrameNumber) -> Option<Arc<VideoFrame>> {
        let passed = self.last_decoded.is_some_and(|d| due <= d);
        let frame = if passed || self.shown.is_some_and(|s| due < s) { self.cache.get(due)? } else { return None };
        self.shown = Some(due);
        Some(frame)
    }

    /// Starts the source at `due` when there is none, or when frames come in order and the
    /// due one is behind (gone), far ahead (a seek beats decoding through), or already
    /// behind the source: playing out of the cache into frames the source went past (else
    /// the picture freezes at the cache's end). A source started at `due` that gives a later
    /// frame is not started again: `due` is not in the file, and the frame before is shown.
    fn start_if_needed(&mut self, due: FrameNumber) {
        let behind = self.shown.is_some_and(|s| due < s);
        let far_ahead = self.last_decoded.is_some_and(|d| due.0 > d.0.saturating_add(DECODE_THROUGH));
        let source_past = self.started_at != Some(due)
            && self.held.as_ref().map_or_else(|| self.last_decoded.is_some_and(|d| due <= d), |h| h.number() > due);
        if behind || far_ahead || source_past || self.source.is_none() {
            self.restart(due);
        }
    }

    /// Whether a frame is awaited: the one due was asked for and has not come yet (a
    /// source is decoding towards it). The loop ticks often while it is.
    #[must_use]
    pub fn is_awaiting(&self) -> bool {
        self.asked.is_some_and(|due| self.shown != Some(due))
    }

    /// How many frames the cache holds, for tests and the log.
    #[must_use]
    pub fn cached(&self) -> usize {
        self.cache.len()
    }

    /// Starts decoding again from `from`.
    fn restart(&mut self, from: FrameNumber) {
        self.held = None;
        self.best = None;
        self.last_decoded = None;
        self.shown = None;
        // Past the end there is only the last frame; what is said names it.
        let from = FrameNumber(self.expected.map_or(from.0, |n| from.0.min(n.saturating_sub(1))));
        self.started_at = Some(from);
        self.source = match (self.open)(from, Span::From) {
            Ok(source) => Some(source),
            Err(e) => {
                // Said once. No frames come until the frame due goes back again, which asks
                // again: a failure is not kept for good, and not retried on every tick.
                crate::log_warn!("cannot start decoding the clip: {}", e.message());
                self.failure = Some(e);
                Some(Box::new(NoFrames))
            }
        };
    }
}

impl std::fmt::Debug for FrameFeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FrameFeed(shown {:?}, held {:?})", self.shown, self.held)
    }
}

#[cfg(test)]
mod tests;
