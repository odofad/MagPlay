//! Headless: the sound thread on a `NullAudioSink` the test pulls from.

use super::*;
use crate::clock::SoundClock;
use crate::fixture::Manifest;
use crate::media;
use crate::sound::NullAudioSink;

const RATE: u32 = 48_000;

/// An engine on a shared null sink, with the clip `name` open.
fn engine_with(name: &str) -> (SoundEngine, NullAudioSink) {
    let (producer, consumer) = SoundEngine::ring_for(RATE);
    let sink = NullAudioSink::new(consumer, RATE);
    let engine = SoundEngine::spawn(Box::new(sink.clone()), producer).expect("the sound thread");
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip(name));
    let info = media::probe(&path).expect("probe");
    engine.send(Control::Open { path, info: Box::new(info), choice: SoundChoice::default() });
    (engine, sink)
}

/// Pulls `frames` stereo frames as a device would, waiting for the thread to fill the ring.
fn pull(sink: &NullAudioSink, frames: usize) -> Vec<f32> {
    let mut out = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(20);
    while out.len() < frames * OUT_CHANNELS {
        let want = (frames * OUT_CHANNELS - out.len()).min(512);
        if sink.available() < want {
            assert!(Instant::now() < deadline, "the sound thread stopped filling the ring");
            std::thread::yield_now();
            continue;
        }
        let mut chunk = vec![0.0f32; want];
        sink.pull(&mut chunk);
        out.extend_from_slice(&chunk);
    }
    out
}

fn power_at(samples: &[f32], freq: f64) -> f64 {
    let coefficient = 2.0 * (2.0 * std::f64::consts::PI * freq / f64::from(RATE)).cos();
    let (mut s1, mut s2) = (0.0, 0.0);
    for &x in samples {
        let s0 = f64::from(x) + coefficient * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    s1 * s1 + s2 * s2 - coefficient * s1 * s2
}

#[test]
fn playing_fills_the_ring_with_every_channel_and_the_playhead_follows_the_sink() {
    let (engine, sink) = engine_with("ch8.mp4");
    assert!(engine.playhead().is_none(), "nothing plays before Play");
    engine.send(Control::Play { seconds: 2.0 });
    let out = pull(&sink, RATE as usize);
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    let right: Vec<f32> = out.iter().skip(1).step_by(2).copied().collect();
    for tone in [440.0, 620.0, 830.0, 160.0, 1330.0, 1610.0, 1910.0, 2230.0] {
        assert!(power_at(&left, tone) > 1.0 && power_at(&right, tone) > 1.0, "{tone} Hz on both sides");
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while engine.playhead().is_none_or(|p| p < Duration::from_secs(3)) && Instant::now() < deadline {
        std::thread::yield_now();
    }
    // Exactly one second was played from 2.0: the playhead is the sink's count, nothing else.
    assert_eq!(engine.playhead(), Some(Duration::from_secs(3)));
    engine.send(Control::Stop);
    let deadline = Instant::now() + Duration::from_secs(5);
    while engine.playhead().is_some() && Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert!(engine.playhead().is_none(), "stopped");
}

#[test]
fn a_change_of_choice_is_heard_from_the_next_frames() {
    use crate::command::{ChannelMap, FlatChannel};
    let (engine, sink) = engine_with("mono4.mp4");
    engine.send(Control::Play { seconds: 0.0 });
    let _ = pull(&sink, 4800);
    engine.send(Control::Choice(SoundChoice {
        channels: Some(vec![FlatChannel(2)]),
        map: ChannelMap::Mix,
        volume: 1.0,
        mute: false,
    }));
    // What the ring already held carries the old choice: a ring's worth goes by first.
    let _ = pull(&sink, RATE as usize / 2);
    let out = pull(&sink, RATE as usize);
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    assert!(
        power_at(&left, 830.0) > 20.0 * power_at(&left, 440.0),
        "channel 2 alone: 830 Hz {} vs 440 Hz {}",
        power_at(&left, 830.0),
        power_at(&left, 440.0)
    );
}

#[test]
fn a_clip_with_no_audio_plays_silence_and_ends_without_complaint() {
    let (engine, sink) = engine_with("silent.mp4");
    engine.send(Control::Play { seconds: 0.0 });
    let deadline = Instant::now() + Duration::from_secs(5);
    while engine.playhead().is_none() && Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert!(engine.playhead().is_some(), "time passes even with no sound");
    assert_eq!(sink.available(), 0, "nothing to play");
}

/// The stick's finding 2 of 24 December 2026: a `Play` while the ring still holds the
/// sound of the place before must not play that sound, nor count it as played.
#[test]
fn play_while_playing_passes_over_the_rings_stale_sound_and_the_clock_starts_at_the_new_place() {
    let (engine, sink) = engine_with("sync.mp4");
    engine.send(Control::Play { seconds: 0.0 });
    // Play a little, then leave the ring full of the sound of the first second.
    pull(&sink, 1000);
    let deadline = Instant::now() + Duration::from_secs(5);
    while sink.available() < RATE as usize / 10 && Instant::now() < deadline {
        std::thread::yield_now();
    }
    let clock = engine.clock();
    let before = clock.playhead().expect("playing");
    // A seek while playing: to 20 ms before the beep at 2 s.
    engine.send(Control::Play { seconds: 1.98 });
    let deadline = Instant::now() + Duration::from_secs(5);
    while clock.playhead().is_some_and(|p| p.start == before.start) && Instant::now() < deadline {
        std::thread::yield_now();
    }
    while clock.playhead().is_none() && Instant::now() < deadline {
        std::thread::yield_now();
    }
    let started = clock.playhead().expect("playing again");
    assert_ne!(started.start, before.start, "a new start of play");
    assert!(
        started.at <= Duration::from_millis(1990),
        "the clock starts at the new place, not after the stale sound: {started:?}"
    );
    // What is pulled next is the new place: 20 ms of quiet, then the beep, never the old sound.
    let out = pull(&sink, RATE as usize / 10);
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    let quiet = &left[..RATE as usize * 15 / 1000];
    let beep = &left[RATE as usize * 25 / 1000..RATE as usize * 60 / 1000];
    assert!(
        power_at(beep, 3000.0) > 20.0 * power_at(quiet, 3000.0),
        "the beep at 2 s comes 20 ms in: before {} vs at {}",
        power_at(quiet, 3000.0),
        power_at(beep, 3000.0)
    );
    let after = clock.playhead().expect("playing");
    let pulled = Duration::from_secs_f64(0.1);
    assert!(
        after.at >= Duration::from_millis(1980) + pulled && after.at <= Duration::from_millis(1990) + pulled,
        "{after:?}"
    );
}
