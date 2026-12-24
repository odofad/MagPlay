//! The sync test (PLAN §5; build plan M2.8): over a minute of playback with sound as the
//! master clock, every flash frame is due within one frame of its beep.
//!
//! Headless: the sound thread fills the ring, the test plays it out as a device would, 10 ms
//! at a time, and after each 10 ms asks the player which frame is due. The beeps are found
//! in the sound played; the flash frames are the manifest's.

use magplay_core::clock::ManualClock;
use magplay_core::command::event::PlayState;
use magplay_core::command::{Command, Open};
use magplay_core::fixture::Manifest;
use magplay_core::media;
use magplay_core::player::Player;
use magplay_core::sound::engine::{Control, SoundEngine};
use magplay_core::sound::mixer::SoundChoice;
use magplay_core::sound::{NullAudioSink, OUT_CHANNELS};
use std::time::{Duration, Instant};

const RATE: u32 = 48_000;
/// The beep's frequency and length (fixtures/make.py).
const BEEP_HZ: f64 = 3000.0;
/// Played out 10 ms at a time, as a device's period.
const STEP_FRAMES: usize = 480;
/// The beep is found in windows this long.
const WINDOW: usize = 240;

/// The power of `freq` in `samples`, by Goertzel's method.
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

/// The sample at which each beep starts: the first window with the beep after one without.
fn beep_onsets(left: &[f32]) -> Vec<usize> {
    let powers: Vec<f64> = left.chunks_exact(WINDOW).map(|w| power_at(w, BEEP_HZ)).collect();
    let loudest = powers.iter().copied().fold(0.0, f64::max);
    let on: Vec<bool> = powers.iter().map(|&p| p > loudest / 10.0).collect();
    (0..on.len()).filter(|&i| on[i] && (i == 0 || !on[i - 1])).map(|i| i * WINDOW).collect()
}

#[test]
fn every_flash_frame_is_due_within_one_frame_of_its_beep_over_a_minute() {
    let manifest = Manifest::load();
    let clip = manifest.clip("sync.mp4");
    let path = manifest.path_of(clip);
    let info = media::probe(&path).expect("probe");
    // §14 allowed: a manifest key, not the protocol's word.
    let flashes: Vec<u64> =
        clip.value("flash").expect("flash frames").split_whitespace().map(|f| f.parse().expect("a frame")).collect();
    let rate = info.video.timeline.rate();
    let frame_samples = f64::from(RATE) * f64::from(rate.den()) / f64::from(rate.num());

    let (producer, consumer) = SoundEngine::ring_for(RATE);
    let sink = NullAudioSink::new(consumer, RATE);
    let engine = SoundEngine::spawn(Box::new(sink.clone()), producer).expect("the sound thread");
    // The monotonic clock never moves: only sound can carry the picture.
    let mut player = Player::new(Box::new(ManualClock::new()));
    player.set_sound_clock(Box::new(engine.clock()));
    let open =
        Open { path: path.to_string_lossy().into_owned(), title: None, start_tc: None, frame: None, play: Some(true) };
    player.apply(&Command::Open(open)).expect("opens");
    engine.send(Control::Open { path: path.clone(), info: Box::new(info.clone()), choice: SoundChoice::default() });
    engine.send(Control::Play { seconds: 0.0 });

    // Play it out: 10 ms of sound, then the frame due, until the clip ends.
    let mut played = Vec::new();
    let mut due_at = Vec::new();
    let mut step = vec![0.0f32; STEP_FRAMES * OUT_CHANNELS];
    let deadline = Instant::now() + Duration::from_secs(120);
    // The clip's sound in samples, less a step: the codec's padding may end a little short.
    let sound_ends =
        usize::try_from(info.video.frames * u64::from(RATE) * u64::from(rate.den()) / u64::from(rate.num()))
            .expect("samples")
            .saturating_sub(2 * STEP_FRAMES);
    while player.state() == PlayState::Playing {
        assert!(Instant::now() < deadline, "the clip did not end in time");
        // Wait for the sound thread while the clip has sound left; past its end, a device
        // plays silence and time goes on.
        if sink.available() < step.len() && played.len() / OUT_CHANNELS + STEP_FRAMES <= sound_ends {
            std::thread::yield_now();
            continue;
        }
        sink.pull(&mut step);
        played.extend_from_slice(&step);
        player.tick();
        due_at.push((player.frame().expect("open").0, played.len() / OUT_CHANNELS));
    }
    assert_eq!(player.state(), PlayState::Ended);

    let left: Vec<f32> = played.iter().step_by(OUT_CHANNELS).copied().collect();
    let beeps = beep_onsets(&left);
    assert_eq!(beeps.len(), flashes.len(), "a beep for every flash: {beeps:?}");
    let mut worst = 0.0f64;
    for (&flash, &beep) in flashes.iter().zip(&beeps) {
        // When the flash frame first became due, in samples played.
        let shown =
            due_at.iter().find(|&&(frame, _)| frame >= flash).map(|&(_, at)| at).expect("the flash frame came due");
        let off = (shown as f64 - beep as f64) / frame_samples;
        worst = worst.max(off.abs());
        assert!(
            off.abs() <= 1.0,
            "flash frame {flash}: due {off:.2} frames from its beep (sample {beep}, due at {shown})"
        );
    }
    // The test's own grain: a 10 ms step is 0.3 frames at 29.97, and the frame due rounds
    // down, so up to about 0.6 is the test's; more would be MagPlay's drift.
    assert!(worst <= 0.8, "the worst flash is {worst:.2} frames from its beep");
    assert!(worst > 0.0, "a worst of exactly 0 means nothing was measured");
}

/// The stick's finding 2 of 24 December 2026: after a seek while playing, the beeps were
/// 4 to 5 frames behind the flashes until the next pause. Here: two seconds from the start,
/// a seek to frame 300 while playing, then three seconds on; at every beep the frame due is
/// within a frame of a flash frame, after the seek as before it.
#[test]
fn after_a_seek_while_playing_the_beeps_stay_within_a_frame_of_the_flashes() {
    let manifest = Manifest::load();
    let clip = manifest.clip("sync.mp4");
    let path = manifest.path_of(clip);
    let info = media::probe(&path).expect("probe");
    // §14 allowed: a manifest key, not the protocol's word.
    let flashes: Vec<u64> =
        clip.value("flash").expect("flash frames").split_whitespace().map(|f| f.parse().expect("a frame")).collect();
    let (producer, consumer) = SoundEngine::ring_for(RATE);
    let sink = NullAudioSink::new(consumer, RATE);
    let engine = SoundEngine::spawn(Box::new(sink.clone()), producer).expect("the sound thread");
    let mut player = Player::new(Box::new(ManualClock::new()));
    player.set_sound_clock(Box::new(engine.clock()));
    let open =
        Open { path: path.to_string_lossy().into_owned(), title: None, start_tc: None, frame: None, play: Some(true) };
    player.apply(&Command::Open(open)).expect("opens");
    engine.send(Control::Open { path: path.clone(), info: Box::new(info.clone()), choice: SoundChoice::default() });
    engine.send(Control::Play { seconds: 0.0 });

    let seek_at = 2 * RATE as usize;
    let stop_at = 5 * RATE as usize;
    let mut played = Vec::new();
    let mut due_at = Vec::new();
    let mut step = vec![0.0f32; STEP_FRAMES * OUT_CHANNELS];
    let mut sought = false;
    let deadline = Instant::now() + Duration::from_secs(60);
    while played.len() / OUT_CHANNELS < stop_at {
        assert!(Instant::now() < deadline, "the sound thread stopped filling the ring");
        if played.len() / OUT_CHANNELS >= seek_at && !sought {
            // A seek while playing, as the loop does it: the player first, then sound from
            // the frame due, with the ring still full of the sound of the place before (a
            // device keeps it full; here the thread is given the time to fill it).
            while sink.available() < RATE as usize / 8 * OUT_CHANNELS && Instant::now() < deadline {
                std::thread::yield_now();
            }
            let seek = magplay_core::command::Seek {
                frame: Some(magplay_core::time::FrameNumber(300)),
                seconds: None,
                tc: None,
            };
            player.apply(&Command::Seek(seek)).expect("seeks");
            let frame = player.frame().expect("open");
            engine.send(Control::Play { seconds: info.video.timeline.seconds_of(frame) });
            sought = true;
        }
        if sink.available() < step.len() {
            std::thread::yield_now();
            continue;
        }
        sink.pull(&mut step);
        played.extend_from_slice(&step);
        player.tick();
        due_at.push((player.frame().expect("open").0, played.len() / OUT_CHANNELS));
    }
    assert_eq!(player.state(), PlayState::Playing);
    let left: Vec<f32> = played.iter().step_by(OUT_CHANNELS).copied().collect();
    let beeps = beep_onsets(&left);
    assert!(beeps.len() >= 4, "beeps before and after the seek: {beeps:?}");
    let frame_samples =
        f64::from(RATE) * f64::from(info.video.timeline.rate().den()) / f64::from(info.video.timeline.rate().num());
    let mut after_seek = 0;
    for &beep in &beeps {
        // The frame due when the beep started, and the flash frame nearest it.
        let (due, at) = *due_at.iter().find(|&&(_, at)| at >= beep).expect("the beep is inside what was played");
        let flash = flashes.iter().min_by_key(|&&f| f.abs_diff(due)).expect("a flash");
        let late = (at - beep) as f64 / frame_samples;
        let off = due as f64 - *flash as f64 - late;
        assert!(
            off.abs() <= 1.0,
            "at the beep at sample {beep} the frame due is {due}, {off:.2} frames from the flash frame {flash}"
        );
        if beep >= seek_at {
            after_seek += 1;
        }
    }
    assert!(after_seek >= 2, "beeps after the seek were checked: {beeps:?}");
}
