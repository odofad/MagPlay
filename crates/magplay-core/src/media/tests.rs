//! Tests of opening clips: every fixture against what its manifest says it holds, and the
//! broken files against the error code each must give.

use super::*;
use crate::fixture::{Manifest, ManifestClip};

fn probe_clip(manifest: &Manifest, clip: &ManifestClip) -> Result<MediaInfo, Error> {
    probe(&manifest.path_of(clip))
}

/// The manifest's `colour` key: `bt709 limited`, `bt601 limited`, `bt709 full` or `none`.
fn colour_in(clip: &ManifestClip) -> Colour {
    let text = clip.value("colour").expect("a colour key");
    if text == "none" {
        return Colour { matrix: Matrix::Bt709, range: Range::Limited, tagged: Tagged::No };
    }
    let (matrix, range) = text.split_once(' ').expect("matrix and range");
    Colour {
        matrix: if matrix == "bt601" { Matrix::Bt601 } else { Matrix::Bt709 },
        range: if range == "full" { Range::Full } else { Range::Limited },
        tagged: Tagged::Yes,
    }
}

#[test]
fn every_clip_opens_as_its_manifest_says() {
    let manifest = Manifest::load();
    let mut checked = 0;
    // Clips the manifest describes in full: not the broken files (tested below).
    for clip in manifest.clips().iter().filter(|c| c.value("codec").is_some()) {
        let name = clip.name();
        let info = probe_clip(&manifest, clip).unwrap_or_else(|e| panic!("{name}: {e}"));
        let v = &info.video;
        assert_eq!(v.frames, clip.frames(), "{name}: frames");
        assert_eq!(Some(v.timeline.rate()), clip.rate(), "{name}: rate");
        assert_eq!(format!("{}x{}", v.width, v.height), clip.value("size").expect("a size"), "{name}: size");
        assert_eq!(v.pixel_format, clip.value("pixels").expect("pixels"), "{name}: pixels");
        assert_eq!(v.colour, colour_in(clip), "{name}: colour");
        let timecode = clip.value("timecode").filter(|t| *t != "none");
        assert_eq!(info.timecode.as_deref(), timecode, "{name}: timecode");
        let audio: Vec<(String, u32)> = clip
            .values("audio")
            .map(|line| {
                let mut words = line.split_whitespace();
                let layout = words.next().expect("a layout").to_owned();
                (layout, u32::try_from(words.count()).expect("a few tones"))
            })
            .collect();
        let got: Vec<(String, u32)> = info.audio.iter().map(|a| (a.layout_name.clone(), a.channels)).collect();
        assert_eq!(got, audio, "{name}: audio streams");
        checked += 1;
    }
    assert!(checked >= 27, "only {checked} clips checked");
}

#[test]
fn broken_files_give_their_error_codes() {
    let manifest = Manifest::load();
    let mut checked = 0;
    for clip in manifest.clips() {
        let Some(code) = clip.value("error") else { continue };
        let e = probe_clip(&manifest, clip).expect_err(clip.name());
        let want: ErrorCode = serde_json::from_str(&format!("\"{code}\"")).expect("a protocol error code");
        assert_eq!(e.code(), want, "{}: {}", clip.name(), e.message());
        checked += 1;
    }
    assert_eq!(checked, 4, "empty, not media, no index, no video");
}

#[test]
fn a_missing_file_is_not_found_and_a_folder_is_unreadable() {
    assert_eq!(probe(Path::new("/nonexistent/A001.mp4")).expect_err("missing").code(), ErrorCode::NotFound);
    assert_eq!(probe(&crate::fixture::folder()).expect_err("a folder").code(), ErrorCode::Unreadable);
}

#[test]
fn opened_lists_every_channel_of_every_stream_in_flat_order() {
    let manifest = Manifest::load();
    let mono4 = probe_clip(&manifest, manifest.clip("mono4.mp4")).expect("opens").opened("/c/mono4.mp4");
    let flat: Vec<(u32, u32, &str)> =
        mono4.audio.iter().map(|a| (a.stream, a.channel, a.layout_name.as_str())).collect();
    assert_eq!(flat, [(0, 0, "mono"), (1, 0, "mono"), (2, 0, "mono"), (3, 0, "mono")]);
    let ch8 = probe_clip(&manifest, manifest.clip("ch8.mp4")).expect("opens").opened("/c/ch8.mp4");
    assert_eq!(ch8.audio.len(), 8);
    assert_eq!(ch8.channels_total, 8);
    assert!(ch8.audio.iter().enumerate().all(|(i, a)| a.stream == 0 && a.channel as usize == i));
    // Magvault's proxies since D54: one mono stream per channel, in camera order.
    for (name, count) in [("mono8.mp4", 8), ("mono12.mp4", 12)] {
        let opened = probe_clip(&manifest, manifest.clip(name)).expect("opens").opened(name);
        assert_eq!(opened.audio.len(), count, "{name}");
        assert!(
            opened
                .audio
                .iter()
                .enumerate()
                .all(|(i, a)| a.stream as usize == i && a.channel == 0 && a.layout_name == "mono"),
            "{name}"
        );
    }
    let opened = probe_clip(&manifest, manifest.clip("2997-g30.mp4")).expect("opens").opened("/c/x.mp4");
    assert_eq!((opened.frames, opened.fps.to_string()), (180, "30000/1001".to_owned()));
    assert!((opened.duration_s - 180.0 * 1001.0 / 30000.0).abs() < 1e-9);
    assert_eq!(opened.timecode.as_deref(), Some("00:08:58;00"));
}

#[test]
fn a_cut_or_damaged_file_still_opens_as_its_index_says() {
    let manifest = Manifest::load();
    for name in ["broken-cut.mp4", "broken-damaged.mp4"] {
        let info = probe_clip(&manifest, manifest.clip(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(info.video.frames, 150, "{name}");
    }
}

fn timeline(rate: (u32, u32), time_base: (u32, u32)) -> Timeline {
    let rate = FrameRate::new(rate.0, rate.1).expect("rate");
    Timeline::new(Pts(0), rate, TimeBase::new(time_base.0, time_base.1).expect("time base"))
}

#[test]
fn with_no_count_in_the_index_the_frames_are_those_in_the_duration() {
    let t = timeline((25, 1), (1, 90_000));
    assert_eq!(frame_count(&t, Pts(0), 0, 90_000 * 4).expect("frames"), 100);
    assert_eq!(frame_count(&t, Pts(0), 77, 90_000 * 4).expect("frames"), 77, "the index's count wins");
}

#[test]
fn a_length_that_cannot_be_worked_out_is_unreadable_not_0_frames() {
    // A duration so long its frame number does not fit: no count can be given.
    let t = timeline((60_000, 1), (1, 1));
    let e = frame_count(&t, Pts(0), 0, i64::MAX).expect_err("no count");
    assert_eq!(e.code(), ErrorCode::Unreadable);
}

#[test]
fn a_clip_with_more_than_16_channels_lists_the_first_16_and_says_how_many() {
    let manifest = Manifest::load();
    let mut info = probe_clip(&manifest, manifest.clip("mono12.mp4")).expect("opens");
    // 24 mono streams: more than any camera format Magvault knows writes.
    let more = info.audio.clone();
    info.audio.extend(more);
    let opened = info.opened("/c/mono24.mp4");
    assert_eq!(opened.audio.len(), MAX_CHANNELS);
    assert_eq!(opened.channels_total, 24);
    assert_eq!((opened.audio[15].stream, opened.audio[15].channel), (15, 0));
}
