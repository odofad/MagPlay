//! Headless: the tones heard on each side are the ones chosen.

use super::*;
use crate::fixture::Manifest;
use crate::media::audio::AudioDecoder;
use crate::media::{self, MediaInfo};
use std::path::Path;

const RATE: u32 = 48_000;

/// The power of `freq` in `samples` at `RATE`, by Goertzel's method.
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

/// The tones of every flat channel, from the manifest.
fn tones(clip: &crate::fixture::ManifestClip) -> Vec<f64> {
    // §14 allowed: a manifest key, not the protocol's word.
    clip.values("audio")
        .flat_map(|line| line.split_whitespace().skip(1).map(|t| t.parse::<f64>().expect("a tone")))
        .collect()
}

/// One second of stereo from a clip, mixed with `choice`.
fn second_of(path: &Path, info: &MediaInfo, choice: SoundChoice) -> (Vec<f32>, Vec<f32>) {
    let counts: Vec<usize> = info.audio.iter().map(|a| usize::try_from(a.channels).expect("count")).collect();
    let mut mixer = Mixer::new(&counts, 0, choice);
    for stream in 0..u32::try_from(counts.len()).expect("count") {
        let mut decoder = AudioDecoder::open(path, info, stream, RATE).expect("open");
        while mixer.ready() < RATE as usize {
            match decoder.next_chunk().expect("chunk") {
                Some(chunk) => mixer.push(&chunk),
                None => {
                    mixer.ended(stream);
                    break;
                }
            }
        }
    }
    let mut out = vec![0.0f32; 2 * RATE as usize];
    mixer.mix_into(&mut out);
    let left = out.iter().step_by(2).copied().collect();
    let right = out.iter().skip(1).step_by(2).copied().collect();
    (left, right)
}

/// Which of `all` tones a side carries: those with real power.
fn heard(side: &[f32], all: &[f64]) -> Vec<usize> {
    let powers: Vec<f64> = all.iter().map(|&t| power_at(side, t)).collect();
    let loudest = powers.iter().copied().fold(0.0, f64::max);
    (0..all.len()).filter(|&i| powers[i] > loudest / 20.0 && powers[i] > 1.0).collect()
}

fn choice(channels: &[u32], map: ChannelMap) -> SoundChoice {
    SoundChoice { channels: Some(channels.iter().map(|&c| FlatChannel(c)).collect()), map, ..SoundChoice::default() }
}

#[test]
fn mix_puts_every_chosen_channel_on_both_sides() {
    let manifest = Manifest::load();
    let clip = manifest.clip("ch8.mp4");
    let (path, all) = (manifest.path_of(clip), tones(clip));
    let info = media::probe(&path).expect("probe");
    let (l, r) = second_of(&path, &info, SoundChoice::default());
    assert_eq!(heard(&l, &all), (0..8).collect::<Vec<_>>(), "every channel left");
    assert_eq!(heard(&r, &all), (0..8).collect::<Vec<_>>(), "every channel right");
    let (l, r) = second_of(&path, &info, choice(&[2, 5], ChannelMap::Mix));
    assert_eq!(heard(&l, &all), [2, 5]);
    assert_eq!(heard(&r, &all), [2, 5]);
}

#[test]
fn lr_goes_left_right_in_camera_order_whatever_order_is_asked() {
    let manifest = Manifest::load();
    let clip = manifest.clip("mono8.mp4");
    let (path, all) = (manifest.path_of(clip), tones(clip));
    let info = media::probe(&path).expect("probe");
    let (l, r) = second_of(&path, &info, choice(&[1, 0], ChannelMap::Lr));
    assert_eq!(heard(&l, &all), [0], "CH1 left");
    assert_eq!(heard(&r, &all), [1], "CH2 right");
    let (l, r) = second_of(&path, &info, choice(&[3, 0, 2, 1], ChannelMap::Lr));
    assert_eq!(heard(&l, &all), [0, 2]);
    assert_eq!(heard(&r, &all), [1, 3]);
}

#[test]
fn one_channel_under_lr_plays_on_both_sides() {
    let manifest = Manifest::load();
    let clip = manifest.clip("mono4.mp4");
    let (path, all) = (manifest.path_of(clip), tones(clip));
    let info = media::probe(&path).expect("probe");
    let (l, r) = second_of(&path, &info, choice(&[2], ChannelMap::Lr));
    assert_eq!(heard(&l, &all), [2]);
    assert_eq!(heard(&r, &all), [2]);
}

#[test]
fn volume_scales_and_mute_is_silence_while_time_passes() {
    let manifest = Manifest::load();
    let clip = manifest.clip("25-g1.mp4");
    let path = manifest.path_of(clip);
    let info = media::probe(&path).expect("probe");
    let (l1, _) = second_of(&path, &info, SoundChoice::default());
    let (l2, _) = second_of(&path, &info, SoundChoice { volume: 0.5, ..SoundChoice::default() });
    let (p1, p2) = (power_at(&l1, 440.0), power_at(&l2, 440.0));
    assert!((p2 / p1 - 0.25).abs() < 0.02, "half the volume is a quarter of the power: {}", p2 / p1);
    let counts = [2];
    let mut mixer = Mixer::new(&counts, 0, SoundChoice { mute: true, ..SoundChoice::default() });
    let mut decoder = AudioDecoder::open(&path, &info, 0, RATE).expect("open");
    while mixer.ready() < 1000 {
        mixer.push(&decoder.next_chunk().expect("chunk").expect("samples"));
    }
    let mut out = vec![1.0f32; 2000];
    mixer.mix_into(&mut out);
    assert!(out.iter().all(|&s| s == 0.0), "muted is silent");
    assert_eq!(mixer.position(), 1000, "time still passes");
}

#[test]
fn a_stream_that_has_not_arrived_yet_holds_the_mix_back() {
    let mut mixer = Mixer::new(&[1, 1], 0, SoundChoice::default());
    mixer.push(&AudioChunk { stream: 0, start: 0, planes: vec![vec![0.5; 100]] });
    assert_eq!(mixer.ready(), 0, "stream 1 has nothing yet");
    mixer.push(&AudioChunk { stream: 1, start: 0, planes: vec![vec![0.5; 40]] });
    assert_eq!(mixer.ready(), 40);
    mixer.ended(1);
    assert_eq!(mixer.ready(), 100, "an ended stream no longer holds anything back");
    // A stream not heard does not hold the mix back either.
    let mut mixer = Mixer::new(&[1, 1], 0, choice(&[0], ChannelMap::Mix));
    mixer.push(&AudioChunk { stream: 0, start: 0, planes: vec![vec![0.5; 100]] });
    assert_eq!(mixer.ready(), 100);
}

#[test]
fn the_choice_is_kept_and_each_audio_command_replaces_only_what_it_gives() {
    let kept = SoundChoice { channels: Some(vec![FlatChannel(3)]), map: ChannelMap::Lr, volume: 1.5, mute: false };
    let after = kept.with(&Audio { channels: None, map: None, volume: None, mute: Some(true) });
    assert_eq!(after, SoundChoice { mute: true, ..kept.clone() });
    let after =
        after.with(&Audio { channels: Some(vec![]), map: Some(ChannelMap::Mix), volume: Some(0.0), mute: None });
    assert_eq!(after, SoundChoice { channels: Some(vec![]), map: ChannelMap::Mix, volume: 0.0, mute: true });
}

#[test]
fn channels_the_clip_does_not_have_are_left_out_of_the_routes() {
    let mut mixer = Mixer::new(&[2], 0, choice(&[1, 7], ChannelMap::Lr));
    mixer.push(&AudioChunk { stream: 0, start: 0, planes: vec![vec![0.0; 10], vec![0.5; 10]] });
    let mut out = vec![0.0f32; 4];
    mixer.mix_into(&mut out);
    // Only channel 1 is there, so it is one channel alone: both sides.
    assert!(out.iter().all(|&s| (s - 0.5).abs() < 1e-6), "{out:?}");
}

#[test]
fn set_choice_changes_what_the_next_frames_carry() {
    let mut mixer = Mixer::new(&[1, 1], 0, SoundChoice::default());
    mixer.push(&AudioChunk { stream: 0, start: 0, planes: vec![vec![0.5; 10]] });
    mixer.push(&AudioChunk { stream: 1, start: 0, planes: vec![vec![-0.5; 10]] });
    let mut out = vec![0.0f32; 4];
    mixer.mix_into(&mut out);
    assert!(out.iter().all(|&s| s.abs() < 1e-6), "both cancel: {out:?}");
    mixer.set_choice(choice(&[1], ChannelMap::Mix));
    mixer.mix_into(&mut out);
    assert!(out.iter().all(|&s| (s + 0.5).abs() < 1e-6), "channel 1 alone: {out:?}");
}

#[test]
fn the_meters_show_each_channels_peak_before_volume_and_mute() {
    let manifest = Manifest::load();
    let clip = manifest.clip("ch8.mp4");
    let path = manifest.path_of(clip);
    let info = media::probe(&path).expect("probe");
    // Muted and channel 0 alone: the meters still show every channel.
    let choice = SoundChoice { channels: Some(vec![FlatChannel(0)]), mute: true, ..SoundChoice::default() };
    let mut mixer = Mixer::new(&[8], 0, choice);
    let mut decoder = AudioDecoder::open(&path, &info, 0, RATE).expect("open");
    while mixer.ready() < RATE as usize {
        mixer.push(&decoder.next_chunk().expect("chunk").expect("samples"));
    }
    // From 0.1 s to 0.9 s: no beep (the fixture beeps for 50 ms at each whole second).
    let mut skip = vec![0.0f32; 2 * RATE as usize / 10];
    mixer.mix_into(&mut skip);
    for channel in 0..8 {
        let _ = mixer.meters().take(channel);
    }
    let mut out = vec![0.0f32; 2 * RATE as usize * 8 / 10];
    mixer.mix_into(&mut out);
    assert!(out.iter().all(|&s| s == 0.0), "muted");
    for channel in 0..8 {
        let peak = mixer.meters().take(channel);
        // The fixture's tones are 0.1 high; AAC moves a peak a little.
        assert!((peak - 0.1).abs() < 0.02, "channel {channel} peaks at {peak}");
    }
}

#[test]
fn samples_from_before_the_position_are_dropped_and_the_rest_joins_on() {
    // A decoder started at 1000 gives a chunk from 900: the 100 before are not wanted.
    let mut mixer = Mixer::new(&[1], 1000, SoundChoice::default());
    let planes = vec![(0..200).map(|i| i as f32 / 1000.0).collect::<Vec<f32>>()];
    mixer.push(&AudioChunk { stream: 0, start: 900, planes });
    assert_eq!(mixer.buffered(0), 100);
    let mut out = vec![0.0f32; 4];
    mixer.mix_into(&mut out);
    let bits: Vec<u32> = out.iter().map(|v| v.to_bits()).collect();
    assert_eq!(bits, [0.1, 0.1, 0.101, 0.101].map(f32::to_bits), "sample 1000 is the 100th");
    // Wholly before: nothing.
    mixer.push(&AudioChunk { stream: 0, start: 0, planes: vec![vec![9.0; 50]] });
    assert_eq!(mixer.buffered(0), 98);
}

#[test]
fn a_gap_forward_is_silence_and_a_step_back_replaces_what_was_held() {
    let mut mixer = Mixer::new(&[1], 0, SoundChoice::default());
    mixer.push(&AudioChunk { stream: 0, start: 0, planes: vec![vec![0.5; 10]] });
    mixer.push(&AudioChunk { stream: 0, start: 15, planes: vec![vec![0.5; 5]] });
    assert_eq!(mixer.buffered(0), 20, "ten, five of silence, five");
    let mut out = [0.0f32; 40];
    mixer.mix_into(&mut out[..30]);
    assert!(out[20..30].iter().all(|&s| s == 0.0), "the gap");
    // Back to 12 with an overlap: the five from 15 on go, the new ones stay.
    mixer.push(&AudioChunk { stream: 0, start: 12, planes: vec![vec![0.25; 10]] });
    assert_eq!(mixer.buffered(0), 7, "15 to 22 of the new chunk");
}
