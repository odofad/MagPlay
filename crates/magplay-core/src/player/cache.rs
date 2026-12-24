//! The frame cache: decoded frames kept around the current position, bounded by bytes
//! (build plan M3.2; PLAN §3).
//!
//! Every frame the feed sees goes in, shared (`Arc`), so a step back inside the cache
//! decodes nothing. When the cache is over its limit, the frames furthest from the current
//! position go first, so the ones a logger steps across stay. About 250 frames at 320p fit
//! in the default limit; fewer at HQ sizes.

use crate::media::decode::VideoFrame;
use crate::time::FrameNumber;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The default limit: roughly 250 frames of 320p YUV 4:2:0.
pub const DEFAULT_BYTES: usize = 72 * 1024 * 1024;

/// Frames by number, within a byte budget.
pub struct FrameCache {
    frames: BTreeMap<FrameNumber, Arc<VideoFrame>>,
    bytes: usize,
    limit: usize,
}

impl FrameCache {
    /// A cache holding at most `limit` bytes of frames.
    #[must_use]
    pub fn new(limit: usize) -> Self {
        Self { frames: BTreeMap::new(), bytes: 0, limit }
    }

    /// Keeps `frame`, making room by dropping the frames furthest from `around`. A frame
    /// larger than the whole limit is not kept.
    pub fn insert(&mut self, frame: &Arc<VideoFrame>, around: FrameNumber) {
        let size = frame.bytes();
        if size > self.limit || self.frames.contains_key(&frame.number()) {
            return;
        }
        self.frames.insert(frame.number(), Arc::clone(frame));
        self.bytes += size;
        while self.bytes > self.limit {
            let Some(furthest) = self.furthest_from(around) else { break };
            self.remove(furthest);
        }
    }

    /// The frame numbered `number`, if kept.
    #[must_use]
    pub fn get(&self, number: FrameNumber) -> Option<Arc<VideoFrame>> {
        self.frames.get(&number).cloned()
    }

    /// Whether frame `number` is kept.
    #[must_use]
    pub fn has(&self, number: FrameNumber) -> bool {
        self.frames.contains_key(&number)
    }

    /// How many frames are kept.
    #[must_use]
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// Whether nothing is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// The bytes kept.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// The bytes that could be kept besides, without dropping any.
    #[must_use]
    pub fn room(&self) -> usize {
        self.limit.saturating_sub(self.bytes)
    }

    /// Forgets every frame.
    pub fn clear(&mut self) {
        self.frames.clear();
        self.bytes = 0;
    }

    /// The kept frame furthest from `around`: the first or the last.
    fn furthest_from(&self, around: FrameNumber) -> Option<FrameNumber> {
        let first = *self.frames.keys().next()?;
        let last = *self.frames.keys().next_back()?;
        let (before, after) = (around.0.saturating_sub(first.0), last.0.saturating_sub(around.0));
        Some(if before >= after { first } else { last })
    }

    fn remove(&mut self, number: FrameNumber) {
        if let Some(frame) = self.frames.remove(&number) {
            self.bytes = self.bytes.saturating_sub(frame.bytes());
        }
    }
}

#[cfg(test)]
mod tests;
