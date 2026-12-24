//! The sound device, through `cpal` (ALSA, which reaches PipeWire; build plan M2.5).
//!
//! The callback runs on a real-time thread and does three things: reads the ring, fills what
//! the ring lacks with silence, and counts (coding rulebook §21: no lock, no allocation, no
//! log). Underruns are read and logged by the sound thread, outside the callback.

use crate::error::{Error, ErrorCode};
use crate::sound::ring::{Consumer, Producer};
use crate::sound::{AudioSink, Running, OUT_CHANNELS};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

/// What the callback and the sound thread share.
struct Counts {
    /// Frames handed to the device while running, silence included.
    played: Arc<AtomicU64>,
    /// Callbacks that found the ring short while running.
    underruns: AtomicU64,
    /// Whether the ring is played, or drained to silence.
    running: AtomicBool,
}

/// The default output device, playing the ring as stereo `f32` at its own rate.
pub struct DeviceSink {
    /// Dropping the stream stops it.
    _stream: cpal::Stream,
    rate: u32,
    counts: Arc<Counts>,
}

impl DeviceSink {
    /// Opens the default output device and starts its stream, stopped (see [`Running`]), on
    /// a ring made for the device's rate by `ring_for`; gives the ring's writing end too.
    ///
    /// # Errors
    ///
    /// `no_device` when there is no output device, or it refuses stereo `f32` at its own rate.
    pub fn open(ring_for: impl FnOnce(u32) -> (Producer, Consumer)) -> Result<(Self, Producer), Error> {
        let no_device = |what: String| Error::new(ErrorCode::NoDevice, what);
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or_else(|| no_device("no sound output device".to_string()))?;
        let name = device.description().map_or_else(|_| "an unnamed device".to_string(), |d| d.to_string());
        let default =
            device.default_output_config().map_err(|e| no_device(format!("{name}: no output config: {e}")))?;
        let rate = default.sample_rate();
        let config = cpal::StreamConfig {
            channels: u16::try_from(OUT_CHANNELS).unwrap_or(2),
            sample_rate: rate,
            buffer_size: cpal::BufferSize::Default,
        };
        let counts = Arc::new(Counts {
            played: Arc::new(AtomicU64::new(0)),
            underruns: AtomicU64::new(0),
            running: AtomicBool::new(false),
        });
        let shared = Arc::clone(&counts);
        let (producer, mut consumer) = ring_for(rate);
        let stream = device
            .build_output_stream(
                config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| callback(&mut consumer, &shared, data),
                |e| crate::log_warn!("the sound device reported: {e}"),
                None,
            )
            .map_err(|e| no_device(format!("{name}: cannot open stereo f32 at {rate} Hz: {e}")))?;
        stream.play().map_err(|e| no_device(format!("{name}: cannot start: {e}")))?;
        crate::log_info!("sound through {name} at {rate} Hz");
        Ok((Self { _stream: stream, rate, counts }, producer))
    }
}

/// The callback: the ring to the device, silence for what it lacks; when not running, the
/// ring is drained and only silence goes out, so nothing stale plays on the next start.
fn callback(consumer: &mut Consumer, counts: &Counts, data: &mut [f32]) {
    let got = consumer.pop(data);
    if counts.running.load(Ordering::Acquire) {
        if got < data.len() {
            counts.underruns.fetch_add(1, Ordering::Relaxed);
        }
        counts.played.fetch_add((data.len() / OUT_CHANNELS) as u64, Ordering::Release);
        data[got..].fill(0.0);
    } else {
        data.fill(0.0);
    }
}

impl AudioSink for DeviceSink {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn played_counter(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.counts.played)
    }

    fn underruns(&self) -> u64 {
        self.counts.underruns.load(Ordering::Relaxed)
    }

    fn set_running(&mut self, running: Running) {
        self.counts.running.store(running == Running::Yes, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::ring;

    #[test]
    fn opening_gives_a_device_or_no_device_never_another_error() {
        // With no sound device there is `no_device`; with one, a sink. Either way, no other code.
        match DeviceSink::open(|_| ring::ring(1024)) {
            Ok((sink, _producer)) => assert!(sink.rate() >= 8_000, "a real rate"),
            Err(e) => assert_eq!(e.code(), ErrorCode::NoDevice, "{}", e.message()),
        }
    }

    #[test]
    fn the_callback_counts_while_running_and_drains_when_stopped() {
        let (mut producer, mut consumer) = ring::ring(64);
        let counts = Counts {
            played: Arc::new(AtomicU64::new(0)),
            underruns: AtomicU64::new(0),
            running: AtomicBool::new(true),
        };
        producer.push(&[0.5; 6]);
        let mut data = [1.0f32; 8];
        callback(&mut consumer, &counts, &mut data);
        assert_eq!(data.map(f32::to_bits), [0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0].map(f32::to_bits));
        assert_eq!(counts.played.load(Ordering::Relaxed), 4);
        assert_eq!(counts.underruns.load(Ordering::Relaxed), 1);
        counts.running.store(false, Ordering::Relaxed);
        producer.push(&[0.5; 6]);
        callback(&mut consumer, &counts, &mut data);
        assert!(data.iter().all(|&s| s == 0.0), "silence while stopped");
        assert_eq!(consumer.available(), 0, "the ring was drained");
        assert_eq!(counts.played.load(Ordering::Relaxed), 4, "nothing counted while stopped");
        assert_eq!(counts.underruns.load(Ordering::Relaxed), 1);
    }
}
