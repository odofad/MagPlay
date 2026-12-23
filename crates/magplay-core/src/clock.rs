//! Clocks for playback (PLAN §3; rulebook §16): how much time has passed, as a [`Duration`]
//! since the clock started.
//!
//! Clocks are injected, so tests run on a [`ManualClock`] that moves only when the test
//! moves it. The real clocks are [`MonotonicClock`] (here) and the audio clock (a
//! [`SoundClock`], the sound thread's), never the wall clock: playback must not jump when the
//! system's time is set.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A source of elapsed time for playback.
pub trait Clock: Send + Sync {
    /// Time passed since the clock started. Never goes back.
    fn now(&self) -> Duration;
}

/// The audio clock: where sound is in the clip, while it plays at 1×. The master clock then
/// (PLAN §3), because the device's rate is the one the ear follows.
pub trait SoundClock: Send {
    /// Where sound is now; `None` while no sound plays (paused, muted, another rate, no
    /// device, or the sound thread not started yet).
    fn playhead(&self) -> Option<SoundPosition>;
}

/// Where sound is: seconds into the clip, and which start of play it belongs to, so that a
/// position from before a seek is known for what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundPosition {
    /// Counts up at every start of play; a position with an old count is stale.
    pub start: u64,
    /// Seconds into the clip that the device is playing now.
    pub at: Duration,
}

/// A test double: the sound clock reads what the test sets. Clones share it.
#[derive(Debug, Clone, Default)]
pub struct ManualSoundClock {
    playhead: Arc<Mutex<Option<Duration>>>,
    start: Arc<AtomicU64>,
}

impl ManualSoundClock {
    /// A sound clock with no sound playing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets where sound is, or `None` for no sound playing.
    pub fn set(&self, playhead: Option<Duration>) {
        *self.playhead.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = playhead;
    }

    /// A new start of play: as the sound thread's `Play` does.
    pub fn restart(&self) {
        self.start.fetch_add(1, Ordering::AcqRel);
    }
}

impl SoundClock for ManualSoundClock {
    fn playhead(&self) -> Option<SoundPosition> {
        let at = (*self.playhead.lock().unwrap_or_else(std::sync::PoisonError::into_inner))?;
        Some(SoundPosition { start: self.start.load(Ordering::Acquire), at })
    }
}

/// The system's monotonic clock: real time that the wall clock cannot move.
#[derive(Debug, Clone, Copy)]
pub struct MonotonicClock {
    started: Instant,
}

impl MonotonicClock {
    /// A clock starting now.
    #[must_use]
    pub fn new() -> Self {
        Self { started: Instant::now() }
    }
}

impl Default for MonotonicClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for MonotonicClock {
    fn now(&self) -> Duration {
        self.started.elapsed()
    }
}

/// A test double: time moves only by [`ManualClock::advance`]. Clones share one time, so a
/// test can keep one and give another to the code under test.
#[derive(Debug, Clone, Default)]
pub struct ManualClock {
    nanos: Arc<AtomicU64>,
}

impl ManualClock {
    /// A clock at zero.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves the clock on by `by`.
    pub fn advance(&self, by: Duration) {
        let by = u64::try_from(by.as_nanos()).unwrap_or(u64::MAX);
        self.nanos.fetch_add(by, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Duration {
        Duration::from_nanos(self.nanos.load(Ordering::SeqCst))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manual_clock_moves_only_when_told_and_clones_share_it() {
        let clock = ManualClock::new();
        let given: Box<dyn Clock> = Box::new(clock.clone());
        assert_eq!(given.now(), Duration::ZERO);
        clock.advance(Duration::from_millis(40));
        clock.advance(Duration::from_micros(1));
        assert_eq!(given.now(), Duration::from_micros(40_001));
    }

    #[test]
    fn the_monotonic_clock_never_goes_back() {
        let clock = MonotonicClock::new();
        let mut last = clock.now();
        for _ in 0..1000 {
            let now = clock.now();
            assert!(now >= last);
            last = now;
        }
    }
}
