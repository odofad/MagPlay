//! Sound out: the ring to the audio callback, the sink that plays it, and (M2.4) the mixer
//! that fills it.
//!
//! The mixer writes stereo `f32` frames, left and right interleaved, into the ring. A sink
//! reads them in its callback and plays them; what it has read is the audio clock (M2.6).
//! The real sink is `cpal`'s device (M2.5); `NullAudioSink` is for tests and for playing
//! silent when there is no device (`no_device`, PLAN §4).

pub mod device;
pub mod engine;
pub mod meters;
pub mod mixer;
pub mod ring;

use ring::Consumer;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Whether sound is muted, for the key map and the window (no bare bools, rulebook §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Muted {
    /// Silent.
    On,
    /// Heard.
    Off,
}

impl From<&mixer::SoundChoice> for Muted {
    fn from(choice: &mixer::SoundChoice) -> Self {
        if choice.mute {
            Self::On
        } else {
            Self::Off
        }
    }
}

/// Whether a sink plays the ring, or drains it to silence (while paused, or between clips).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Running {
    /// The ring is played.
    Yes,
    /// The ring is drained; only silence goes out.
    No,
}

/// Stereo out: two samples a frame, left then right.
pub const OUT_CHANNELS: usize = 2;

/// Something that plays what the ring holds.
pub trait AudioSink: Send {
    /// The rate it plays at, in frames a second.
    fn rate(&self) -> u32;
    /// Frames played so far, silence for an underrun included: the audio clock's count.
    fn played(&self) -> u64 {
        self.played_counter().load(Ordering::Acquire)
    }
    /// The count behind [`AudioSink::played`], written by the callback itself, so the clock
    /// reads it with no lag.
    fn played_counter(&self) -> Arc<AtomicU64>;
    /// How many times the ring ran empty while playing.
    fn underruns(&self) -> u64;
    /// Plays the ring, or drains it to silence.
    fn set_running(&mut self, running: Running);
}

/// A sink that plays nothing: a test, or a clock, pulls frames from it. Clones share one
/// sink, so a test can pull from the sink the sound thread owns. (A lock is fine here: this
/// is never a device's callback.)
#[derive(Clone)]
pub struct NullAudioSink {
    inner: Arc<Mutex<NullInner>>,
    rate: u32,
}

struct NullInner {
    consumer: Consumer,
    underruns: u64,
    /// Frames handed out, silence included: the device plays on through an underrun.
    frames: Arc<AtomicU64>,
    running: Running,
}

impl NullAudioSink {
    /// A sink at `rate` reading from `consumer`.
    #[must_use]
    pub fn new(consumer: Consumer, rate: u32) -> Self {
        let inner = NullInner { consumer, underruns: 0, frames: Arc::new(AtomicU64::new(0)), running: Running::No };
        Self { inner: Arc::new(Mutex::new(inner)), rate }
    }

    /// Plays the next frames into `out` (interleaved stereo), as a device's callback would:
    /// what the ring lacks is silence, and counts as one underrun; while not running, the
    /// ring is drained and only silence goes out.
    pub fn pull(&self, out: &mut [f32]) {
        let mut inner = self.lock();
        let got = inner.consumer.pop(out);
        if inner.running == Running::No {
            out.fill(0.0);
            return;
        }
        inner.frames.fetch_add((out.len() / OUT_CHANNELS) as u64, Ordering::Release);
        if got < out.len() {
            inner.underruns += 1;
            out[got..].fill(0.0);
        }
    }

    /// How many samples the ring holds for the next pull.
    #[must_use]
    pub fn available(&self) -> usize {
        self.lock().consumer.available()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, NullInner> {
        // A poisoned lock holds only counts; they are still right to read.
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl AudioSink for NullAudioSink {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn played_counter(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.lock().frames)
    }

    fn underruns(&self) -> u64 {
        self.lock().underruns
    }

    fn set_running(&mut self, running: Running) {
        self.lock().running = running;
    }
}

#[cfg(test)]
mod tests;
