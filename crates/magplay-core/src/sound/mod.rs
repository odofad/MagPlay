//! Sound out: the ring to the audio callback, the sink that plays it, and (M2.4) the mixer
//! that fills it.
//!
//! The mixer writes stereo `f32` frames, left and right interleaved, into the ring. A sink
//! reads them in its callback and plays them; what it has read is the audio clock (M2.6).
//! The real sink is `cpal`'s device (M2.5); `NullAudioSink` is for tests and for playing
//! silent when there is no device (`no_device`, PLAN §4).

pub mod mixer;
pub mod ring;

use ring::Consumer;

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

/// Stereo out: two samples a frame, left then right.
pub const OUT_CHANNELS: usize = 2;

/// Something that plays what the ring holds.
pub trait AudioSink: Send {
    /// The rate it plays at, in frames a second.
    fn rate(&self) -> u32;
    /// Frames played so far, silence for an underrun included: the audio clock's count.
    fn played(&self) -> u64;
    /// How many times the ring ran empty while playing.
    fn underruns(&self) -> u64;
}

/// A sink that plays nothing: a test, or a clock, pulls frames from it.
pub struct NullAudioSink {
    consumer: Consumer,
    rate: u32,
    underruns: u64,
    /// Frames handed out, silence included: the device plays on through an underrun.
    frames: u64,
}

impl NullAudioSink {
    /// A sink at `rate` reading from `consumer`.
    #[must_use]
    pub fn new(consumer: Consumer, rate: u32) -> Self {
        Self { consumer, rate, underruns: 0, frames: 0 }
    }

    /// Plays the next frames into `out` (interleaved stereo), as a device's callback would:
    /// what the ring lacks is silence, and counts as one underrun.
    pub fn pull(&mut self, out: &mut [f32]) {
        let got = self.consumer.pop(out);
        self.frames += (out.len() / OUT_CHANNELS) as u64;
        if got < out.len() {
            self.underruns += 1;
            out[got..].fill(0.0);
        }
    }
}

impl AudioSink for NullAudioSink {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn played(&self) -> u64 {
        self.frames
    }

    fn underruns(&self) -> u64 {
        self.underruns
    }
}

#[cfg(test)]
mod tests;
