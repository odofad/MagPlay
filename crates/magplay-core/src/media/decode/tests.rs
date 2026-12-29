//! Tests of decoding: each frame's number from its time stamp is the number burnt into it,
//! at every rate and keyframe spacing; broken files end or skip cleanly.

use super::*;
use crate::blockcode;
use crate::fixture::Manifest;
use crate::media::probe;

/// The Y sample at a pixel, read through the frame's public planes.
fn luma(frame: &VideoFrame, x: u32, y: u32) -> Option<u32> {
    let plane = frame.plane(0)?;
    if x >= plane.width || y >= plane.height {
        return None;
    }
    let row = usize::try_from(y).ok()? * plane.stride;
    let x = usize::try_from(x).ok()?;
    match frame.layout() {
        PixelLayout::Yuv420 => plane.data.get(row + x).map(|&v| u32::from(v)),
        PixelLayout::Yuv420Ten => {
            let i = row + 2 * x;
            Some(u32::from(u16::from_le_bytes([*plane.data.get(i)?, *plane.data.get(i + 1)?])))
        }
    }
}

/// Every frame of `name`: its number from its time stamp, and the number burnt into it.
fn decode_all(manifest: &Manifest, name: &str) -> (Vec<(FrameNumber, Option<FrameNumber>)>, u64) {
    let clip = manifest.clip(name);
    let path = manifest.path_of(clip);
    let info = probe(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    let place = clip.code_place();
    let mut decoder = VideoDecoder::open(&path, &info).expect("opens");
    let mut frames = Vec::new();
    while let Some(frame) = decoder.next_frame().unwrap_or_else(|e| panic!("{name}: {e}")) {
        let code = place.and_then(|p| blockcode::read(p, |x, y| luma(&frame, x, y)));
        frames.push((frame.number(), code));
    }
    (frames, decoder.skipped())
}

#[test]
fn each_frames_number_is_the_number_burnt_into_it() {
    let manifest = Manifest::load();
    let names = [
        "2397-g1.mp4",
        "2397-g24.mp4",
        "2397-g250.mp4",
        "25-g25.mp4",
        "2997-g30.mp4",
        "2997-g250.mp4",
        "50-g50.mp4",
        "5994-g60.mp4",
        "5994-g250.mp4",
        "hq-hevc8.mp4",
        "hq-hevc10.mp4",
    ];
    for name in names {
        let (frames, skipped) = decode_all(&manifest, name);
        let count = manifest.clip(name).frames();
        let want: Vec<_> = (0..count).map(|n| (FrameNumber(n), Some(FrameNumber(n)))).collect();
        assert_eq!(frames, want, "{name}");
        assert_eq!(skipped, 0, "{name}");
    }
}

#[test]
fn the_decode_thread_sends_every_frame_then_the_end() {
    let manifest = Manifest::load();
    let clip = manifest.clip("2997-g30.mp4");
    let path = manifest.path_of(clip);
    let info = probe(&path).expect("opens");
    let receiver = spawn(path, &info, FrameNumber(0), 4).expect("starts");
    let mut numbers = Vec::new();
    let end = loop {
        match receiver.recv_timeout(std::time::Duration::from_secs(30)).expect("a message in time") {
            Decoded::Frame(frame) => numbers.push(frame.number().0),
            other => break other,
        }
    };
    assert_eq!(numbers, (0..clip.frames()).collect::<Vec<_>>());
    assert!(matches!(end, Decoded::End { skipped: 0 }), "{end:?}");
}

#[test]
fn a_dropped_receiver_stops_the_decode_thread() {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g25.mp4"));
    let info = probe(&path).expect("opens");
    let receiver = spawn(path, &info, FrameNumber(0), 1).expect("starts");
    assert!(matches!(receiver.recv().expect("one frame"), Decoded::Frame(_)));
    drop(receiver);
    // Nothing to wait for: a thread left blocked would show as a hung test run.
}

#[test]
fn a_cut_file_ends_where_its_packets_end() {
    let manifest = Manifest::load();
    let clip = manifest.clip("broken-cut.mp4");
    let packets: u64 = clip.value("packets").expect("packets").parse().expect("a number");
    let (frames, _) = decode_all(&manifest, "broken-cut.mp4");
    let numbers: Vec<u64> = frames.iter().map(|(n, _)| n.0).collect();
    assert_eq!(numbers, (0..packets).collect::<Vec<_>>(), "every whole packet, then the end");
}

#[test]
fn a_damaged_packet_does_not_stop_the_stream() {
    let manifest = Manifest::load();
    let (frames, _) = decode_all(&manifest, "broken-damaged.mp4");
    let numbers: Vec<u64> = frames.iter().map(|(n, _)| n.0).collect();
    assert!(numbers.windows(2).all(|w| w[0] < w[1]), "rising: {numbers:?}");
    assert_eq!(numbers.last(), Some(&149), "the stream goes on to its last frame");
    for (number, code) in frames {
        if let Some(code) = code {
            assert_eq!(code, number, "a frame that reads is the frame it says");
        }
    }
}

#[test]
fn a_decoder_opened_at_n_gives_the_frame_whose_burnt_in_number_is_n_at_every_gop_and_rate() {
    let manifest = Manifest::load();
    let mut checked = 0;
    // Every rate at every keyframe spacing; one of each also as HEVC and 10-bit.
    // §4 allowed: the fixtures' names say their GOP and kind; the manifest has no other mark.
    let with_gop = |name: &str| name.contains("-g") || name.starts_with("hq-");
    let clips: Vec<_> =
        manifest.clips().iter().filter(|c| c.code_place().is_some() && with_gop(c.name())).cloned().collect();
    assert!(clips.len() >= 15, "{} clips with a GOP in their name", clips.len());
    for clip in &clips {
        let path = manifest.path_of(clip);
        let info = probe(&path).unwrap_or_else(|e| panic!("{}: {e}", clip.name()));
        let place = clip.code_place().expect("a code");
        let last = info.video.frames - 1;
        // The first, inside a GOP, on a keyframe, before and after a GOP edge, the last.
        for target in [0, 1, 7, 24, 25, 26, 29, 30, 31, 60, last / 2, last - 1, last] {
            let target = target.min(last);
            let mut decoder = VideoDecoder::open_at(&path, &info, FrameNumber(target)).expect("opens at");
            let frame = decoder
                .next_frame()
                .expect("decodes")
                .unwrap_or_else(|| panic!("{}: no frame at {target}", clip.name()));
            assert_eq!(
                frame.number(),
                FrameNumber(target),
                "{}: the first frame after opening at {target}",
                clip.name()
            );
            let burnt = blockcode::read(place, |x, y| luma(&frame, x, y));
            assert_eq!(burnt, Some(FrameNumber(target)), "{}: the number burnt into frame {target}", clip.name());
            checked += 1;
        }
    }
    assert!(checked >= 15 * 13);
}

#[test]
fn opening_past_the_end_gives_the_last_frame() {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g25.mp4"));
    let info = probe(&path).expect("probe");
    let mut decoder = VideoDecoder::open_at(&path, &info, FrameNumber(10_000)).expect("opens at");
    let frame = decoder.next_frame().expect("decodes").expect("the last frame");
    assert_eq!(frame.number().0, info.video.frames - 1);
    assert!(decoder.next_frame().expect("ends").is_none());
}

#[test]
fn a_decoder_opened_on_a_gop_through_n_gives_the_keyframe_at_or_before_n_through_n_then_ends() {
    let manifest = Manifest::load();
    for (name, gop) in [("25-g1.mp4", 1), ("25-g25.mp4", 25), ("25-g250.mp4", 250)] {
        let path = manifest.path_of(manifest.clip(name));
        let info = probe(&path).expect("probes");
        let last = info.video.frames - 1;
        for target in [0, 1, 24, 25, 26, 57, last] {
            let mut decoder =
                VideoDecoder::open_span(&path, &info, FrameNumber(target), Span::GopThrough).expect("opens");
            let mut numbers = Vec::new();
            while let Some(frame) = decoder.next_frame().expect("decodes") {
                numbers.push(frame.number().0);
            }
            let keyframe = target / gop * gop;
            assert_eq!(numbers, (keyframe..=target).collect::<Vec<_>>(), "{name}: the group through {target}");
            assert!(decoder.next_frame().expect("still the end").is_none());
        }
    }
}

#[test]
fn the_file_is_opened_on_the_decode_thread_and_a_failure_comes_down_the_channel() {
    // The player's loop starts decoding at every seek and at every group backwards: it must
    // not wait for the file, and hears of a failure as it hears of any other.
    let manifest = Manifest::load();
    let info = probe(&manifest.path_of(manifest.clip("25-g25.mp4"))).expect("probes");
    let decoded = spawn(PathBuf::from("/nowhere/gone.mp4"), &info, FrameNumber(40), 4).expect("started");
    match decoded.recv_timeout(std::time::Duration::from_secs(10)).expect("a last word") {
        Decoded::Failed(e) => assert_eq!(e.code(), ErrorCode::Unreadable),
        other => panic!("expected a failure, got {other:?}"),
    }
    assert!(decoded.recv().is_err(), "nothing after it");
}
