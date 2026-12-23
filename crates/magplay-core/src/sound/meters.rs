//! The channel meters: each channel's peak level, from the sound thread to the view with no
//! lock (build plan M2.7; PLAN §2, items 6 and 7).
//!
//! The mixer writes the peak of each channel over the frames it mixed, holding the highest
//! since the view last took it, so a short peak between two screen refreshes is not lost.
//! The view takes the peaks and lets them fall at its own pace. Every channel of the clip is
//! metered, chosen or not: the meters are how a logger sees which channel carries sound.

use crate::media::MAX_CHANNELS;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// The meters of one clip's channels.
#[derive(Debug)]
pub struct Meters {
    /// Each channel's peak since last taken, as `f32` bits.
    peaks: [AtomicU32; MAX_CHANNELS],
    /// How many channels are metered.
    count: AtomicUsize,
}

impl Default for Meters {
    fn default() -> Self {
        Self::new()
    }
}

impl Meters {
    /// Meters with no channels.
    #[must_use]
    pub fn new() -> Self {
        Self { peaks: std::array::from_fn(|_| AtomicU32::new(0)), count: AtomicUsize::new(0) }
    }

    /// Meters `count` channels (at most [`MAX_CHANNELS`]), all at silence.
    pub fn reset(&self, count: usize) {
        self.count.store(count.min(MAX_CHANNELS), Ordering::Release);
        for peak in &self.peaks {
            peak.store(0, Ordering::Relaxed);
        }
    }

    /// How many channels are metered.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count.load(Ordering::Acquire)
    }

    /// Raises `channel`'s held peak to `peak` if higher. Never allocates or waits.
    pub fn raise(&self, channel: usize, peak: f32) {
        let Some(slot) = self.peaks.get(channel) else { return };
        slot.fetch_max(peak.abs().to_bits(), Ordering::Relaxed);
    }

    /// `channel`'s peak since last taken, 0 to 1, and lets go of it.
    #[must_use]
    pub fn take(&self, channel: usize) -> f32 {
        self.peaks.get(channel).map_or(0.0, |p| f32::from_bits(p.swap(0, Ordering::Relaxed)))
    }

    /// `channel`'s held peak, without letting go of it.
    #[must_use]
    pub fn peek(&self, channel: usize) -> f32 {
        self.peaks.get(channel).map_or(0.0, |p| f32::from_bits(p.load(Ordering::Relaxed)))
    }
}

/// A level as the meter shows it: 0 at −60 dBFS and below, 1 at full scale, by decibels.
#[must_use]
pub fn bar_of(level: f32) -> f32 {
    const FLOOR_DB: f32 = -60.0;
    if level <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * level.log10();
    ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_peak_is_held_until_taken_and_the_highest_wins() {
        let meters = Meters::new();
        meters.reset(2);
        meters.raise(0, 0.25);
        meters.raise(0, -0.5);
        meters.raise(0, 0.1);
        assert!((meters.peek(0) - 0.5).abs() < 1e-9);
        assert!((meters.take(0) - 0.5).abs() < 1e-9);
        assert!(meters.take(0).abs() < 1e-9, "let go");
        assert!(meters.take(1).abs() < 1e-9, "never raised");
        assert_eq!(meters.count(), 2);
    }

    #[test]
    fn channels_past_the_sixteen_are_ignored() {
        let meters = Meters::new();
        meters.reset(40);
        assert_eq!(meters.count(), MAX_CHANNELS);
        meters.raise(20, 1.0);
        assert!(meters.take(20).abs() < 1e-9);
    }

    #[test]
    fn the_bar_is_in_decibels_from_minus_60() {
        assert!((bar_of(1.0) - 1.0).abs() < 1e-6);
        assert!((bar_of(0.1) - 2.0 / 3.0).abs() < 1e-6, "-20 dB is two thirds up");
        assert!(bar_of(0.001).abs() < 1e-6, "-60 dB is the floor");
        assert!(bar_of(0.0).abs() < 1e-6);
        assert!((bar_of(2.0) - 1.0).abs() < 1e-6, "clamped");
    }
}
