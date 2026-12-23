//! Every fixture's channels carry a tone each (fixtures/make.py); each must come back on its
//! own channel at its own frequency, at both common device rates.

use super::*;
use crate::fixture::Manifest;
use crate::media;

/// The power of `freq` in `samples` at `rate`, by Goertzel's method.
fn power_at(samples: &[f32], rate: u32, freq: f64) -> f64 {
    let coefficient = 2.0 * (2.0 * std::f64::consts::PI * freq / f64::from(rate)).cos();
    let (mut s1, mut s2) = (0.0, 0.0);
    for &x in samples {
        let s0 = f64::from(x) + coefficient * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    s1 * s1 + s2 * s2 - coefficient * s1 * s2
}

/// The tones each stream's channels carry, from the manifest's `audio:` lines in order.
fn tones_per_stream(clip: &crate::fixture::ManifestClip) -> Vec<Vec<f64>> {
    // §14 allowed: a manifest key, not the protocol's word.
    clip.values("audio")
        .map(|line: &str| line.split_whitespace().skip(1).map(|t| t.parse::<f64>().expect("a frequency")).collect())
        .collect()
}

/// One second of each channel of `stream`, from the clip's start.
fn first_second(path: &Path, info: &MediaInfo, stream: u32, rate: u32) -> (u64, Vec<Vec<f32>>) {
    let mut decoder = AudioDecoder::open(path, info, stream, rate).expect("open");
    let mut planes: Vec<Vec<f32>> = Vec::new();
    let mut first_start = None;
    while planes.first().map_or(0, Vec::len) < rate as usize {
        let Some(chunk) = decoder.next_chunk().expect("chunk") else { break };
        first_start.get_or_insert(chunk.start);
        if planes.is_empty() {
            planes = vec![Vec::new(); chunk.planes.len()];
        }
        for (plane, got) in planes.iter_mut().zip(&chunk.planes) {
            plane.extend_from_slice(got);
        }
    }
    (first_start.expect("samples"), planes)
}

#[test]
fn every_channel_of_every_stream_carries_its_own_tone() {
    let manifest = Manifest::load();
    let mut checked = 0;
    // §14 allowed: a manifest key, not the protocol's word.
    for clip in manifest.clips().iter().filter(|c| !c.name().starts_with("broken-")) {
        let tones = tones_per_stream(clip);
        if tones.is_empty() {
            continue;
        }
        let path = manifest.path_of(clip);
        let info = media::probe(&path).expect("probe");
        assert_eq!(info.audio.len(), tones.len(), "{}: streams", clip.name());
        for (stream, expected) in (0u32..).zip(&tones) {
            for rate in [48_000, 44_100] {
                let (start, planes) = first_second(&path, &info, stream, rate);
                assert_eq!(planes.len(), expected.len(), "{}: stream {stream}'s channels", clip.name());
                assert!(start < rate as u64 / 10, "{}: stream {stream} starts at sample {start}", clip.name());
                for (channel, (plane, &tone)) in planes.iter().zip(expected).enumerate() {
                    // The tone must carry far more power than any other channel's tone.
                    let own = power_at(plane, rate, tone);
                    for &other in expected.iter().filter(|&&o| (o - tone).abs() > 1.0) {
                        let there = power_at(plane, rate, other);
                        assert!(own > 20.0 * there, "{}: stream {stream} channel {channel} at {rate} Hz: {tone} Hz is not alone ({other} Hz has {there:.0} to its {own:.0})", clip.name());
                    }
                    checked += 1;
                }
            }
        }
    }
    assert!(checked >= 2 * (2 + 4 + 8 + 4 + 8 + 12), "only {checked} channels checked: are the fixtures made?");
}

#[test]
fn a_stream_the_clip_does_not_have_is_bad_value() {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("mono4.mp4"));
    let info = media::probe(&path).expect("probe");
    let e = AudioDecoder::open(&path, &info, 4, 48_000).expect_err("no stream 4");
    assert_eq!(e.code(), ErrorCode::BadValue);
}

#[test]
fn the_stream_ends_once_and_its_samples_follow_on_without_gaps() {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g1.mp4"));
    let info = media::probe(&path).expect("probe");
    let mut decoder = AudioDecoder::open(&path, &info, 0, 48_000).expect("open");
    let (mut next, mut total) = (None, 0u64);
    while let Some(chunk) = decoder.next_chunk().expect("chunk") {
        if let Some(expected) = next {
            assert_eq!(chunk.start, expected, "a gap or an overlap");
        }
        next = Some(chunk.start + chunk.samples() as u64);
        total += chunk.samples() as u64;
    }
    assert!(decoder.next_chunk().expect("after the end").is_none());
    // Six seconds of the clip, within the codec's padding.
    let expected = 48_000.0 * info.duration_s();
    assert!((total as f64 - expected).abs() < 48_000.0 * 0.1, "{total} samples for {expected}");
}

#[test]
fn a_decoder_started_at_a_time_gives_samples_from_just_before_it_not_from_the_start() {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("sync.mp4"));
    let info = media::probe(&path).expect("probe");
    let mut decoder = AudioDecoder::open_at(&path, &info, 0, 48_000, 40.0).expect("open at 40 s");
    let first = decoder.next_chunk().expect("chunk").expect("samples");
    let at = first.start as f64 / 48_000.0;
    assert!((38.5..=40.0).contains(&at), "the first chunk starts at {at} s");
    // The beep at 41 s is where it should be: the samples are the clip's, at their time.
    let mut planes = first.planes;
    let start = first.start;
    while planes[0].len() < 48_000 * 3 {
        let chunk = decoder.next_chunk().expect("chunk").expect("samples");
        for (plane, got) in planes.iter_mut().zip(&chunk.planes) {
            plane.extend_from_slice(got);
        }
    }
    let beep_at = |tenths: u64| {
        let from = usize::try_from(tenths * 4_800 - start).expect("after the start");
        power_at(&planes[0][from..from + 2400], 48_000, 3000.0)
    };
    assert!(beep_at(410) > 100.0 * beep_at(405), "the beep at 41 s is there, and not at 40.5");
    assert!(decoder.next_chunk().is_ok());
}

#[test]
fn starting_at_0_or_before_is_the_start() {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g1.mp4"));
    let info = media::probe(&path).expect("probe");
    let mut decoder = AudioDecoder::open_at(&path, &info, 0, 48_000, -3.0).expect("open");
    assert_eq!(decoder.next_chunk().expect("chunk").expect("samples").start, 0);
}
