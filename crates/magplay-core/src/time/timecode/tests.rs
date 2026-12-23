//! Every boundary (coding rulebook §16): minute changes, the tenth minute, midnight,
//! 23.976, 29.97 drop and non-drop, 59.94. The expected counts are worked out by hand from
//! SMPTE 12M, not from the code.

use super::*;

fn tc(text: &str) -> Timecode {
    text.parse().unwrap_or_else(|e: Error| panic!("{text}: {}", e.message()))
}

fn rate(num: u32, den: u32) -> FrameRate {
    FrameRate::new(num, den).expect("a rate")
}

fn base(num: u32, den: u32, drop: DropFrame) -> TimecodeBase {
    TimecodeBase::for_rate(rate(num, den), drop).expect("a base")
}

#[test]
fn timecodes_parse_and_print_as_written() {
    for text in ["00:00:00:00", "23:59:59:29", "01:02:03;04", "10:00:00:00"] {
        assert_eq!(tc(text).to_string(), text);
    }
    assert_eq!(tc("01:02:03;04").drop, DropFrame::Yes);
    assert_eq!(tc("01:02:03:04").drop, DropFrame::No);
    for bad in [
        "24:00:00:00",
        "00:60:00:00",
        "00:00:60:00",
        "1:02:03:04",
        "01:02:03",
        "01:02:03:4",
        "01-02-03-04",
        "",
        "01:02:03:x4",
    ] {
        assert!(bad.parse::<Timecode>().is_err(), "{bad:?} should not parse");
    }
}

#[test]
fn non_drop_counts_straight_through_minutes_hours_and_midnight() {
    let b = base(25, 1, DropFrame::No);
    assert_eq!(b.count_of(tc("00:00:00:00")).expect("tc"), 0);
    assert_eq!(b.count_of(tc("00:01:00:00")).expect("tc"), 1500);
    assert_eq!(b.count_of(tc("01:00:00:00")).expect("tc"), 90_000);
    assert_eq!(b.count_of(tc("23:59:59:24")).expect("tc"), 24 * 90_000 - 1);
    assert_eq!(b.timecode_of(24 * 90_000 - 1).to_string(), "23:59:59:24");
    assert_eq!(b.timecode_of(24 * 90_000).to_string(), "00:00:00:00", "midnight wraps");
    assert_eq!(b.timecode_of(1501).to_string(), "00:01:00:01");
    assert!(b.count_of(tc("00:00:00:25")).is_err(), "no frame 25 at 25 fps");
    assert!(b.count_of(tc("00:00:00;00")).is_err(), "a drop mark on a non-drop clip");
}

#[test]
fn at_23_976_timecode_counts_24_a_second_without_drops() {
    let b = base(24_000, 1001, DropFrame::No);
    assert_eq!(b.nominal, 24);
    assert_eq!(b.count_of(tc("00:01:00:00")).expect("tc"), 1440);
    assert_eq!(b.timecode_of(1440).to_string(), "00:01:00:00");
    assert!(TimecodeBase::for_rate(rate(24_000, 1001), DropFrame::Yes).is_err(), "no drop-frame at 23.976");
    assert!(TimecodeBase::for_rate(rate(25, 1), DropFrame::Yes).is_err());
    assert!(TimecodeBase::for_rate(rate(30, 1), DropFrame::Yes).is_err(), "nor at exactly 30");
}

#[test]
fn at_29_97_drop_frame_skips_two_labels_a_minute_except_every_tenth() {
    let b = base(30_000, 1001, DropFrame::Yes);
    // The first minute: 1800 frames, no drop.
    assert_eq!(b.count_of(tc("00:00:59;29")).expect("tc"), 1799);
    assert!(b.count_of(tc("00:01:00;00")).is_err(), "dropped");
    assert!(b.count_of(tc("00:01:00;01")).is_err(), "dropped");
    assert_eq!(b.count_of(tc("00:01:00;02")).expect("tc"), 1800);
    assert_eq!(b.timecode_of(1800).to_string(), "00:01:00;02");
    assert_eq!(b.timecode_of(1799).to_string(), "00:00:59;29");
    // Ten minutes: 17 982 frames; the tenth minute drops nothing.
    assert_eq!(b.count_of(tc("00:10:00;00")).expect("tc"), 17_982);
    assert_eq!(b.timecode_of(17_982).to_string(), "00:10:00;00");
    assert_eq!(b.timecode_of(17_981).to_string(), "00:09:59;29");
    assert_eq!(b.count_of(tc("00:11:00;02")).expect("tc"), 17_982 + 1800);
    assert_eq!(b.timecode_of(17_982 + 1800).to_string(), "00:11:00;02");
    // An hour: 107 892 frames; a day: 2 589 408.
    assert_eq!(b.count_of(tc("01:00:00;00")).expect("tc"), 107_892);
    assert_eq!(b.timecode_of(107_892).to_string(), "01:00:00;00");
    assert_eq!(b.timecode_of(2_589_407).to_string(), "23:59:59;29");
    assert_eq!(b.timecode_of(2_589_408).to_string(), "00:00:00;00", "midnight wraps");
    // Every count comes back to itself across the first hour.
    for count in (0..107_892).step_by(7) {
        assert_eq!(b.count_of(b.timecode_of(count)).expect("its own"), count, "{count}");
    }
}

#[test]
fn at_29_97_non_drop_is_allowed_and_counts_30_a_second() {
    let b = base(30_000, 1001, DropFrame::No);
    assert_eq!(b.count_of(tc("00:01:00:00")).expect("tc"), 1800);
    assert_eq!(b.timecode_of(1800).to_string(), "00:01:00:00");
    assert!(b.count_of(tc("00:01:00;02")).is_err(), "a drop mark on a non-drop clip");
}

#[test]
fn at_59_94_drop_frame_skips_four_labels_a_minute() {
    let b = base(60_000, 1001, DropFrame::Yes);
    assert_eq!(b.count_of(tc("00:00:59;59")).expect("tc"), 3599);
    for frames in ["00", "01", "02", "03"] {
        assert!(b.count_of(tc(&format!("00:01:00;{frames}"))).is_err(), "{frames} dropped");
    }
    assert_eq!(b.count_of(tc("00:01:00;04")).expect("tc"), 3600);
    assert_eq!(b.timecode_of(3600).to_string(), "00:01:00;04");
    assert_eq!(b.count_of(tc("00:10:00;00")).expect("tc"), 35_964);
    assert_eq!(b.timecode_of(35_964).to_string(), "00:10:00;00");
    assert_eq!(b.timecode_of(5_178_816).to_string(), "00:00:00;00", "a day wraps");
    for count in (0..215_784).step_by(11) {
        assert_eq!(b.count_of(b.timecode_of(count)).expect("its own"), count, "{count}");
    }
}

#[test]
fn a_clips_timecode_starts_where_its_tag_says_and_crosses_midnight() {
    // The fixtures' 29.97 tag: 00:08:58;00. Frame 60 is 00:09:00;02 (00 and 01 dropped).
    let clip = ClipTimecode::new(tc("00:08:58;00"), rate(30_000, 1001)).expect("a clip");
    assert_eq!(clip.of_frame(0).to_string(), "00:08:58;00");
    assert_eq!(clip.of_frame(59).to_string(), "00:08:59;29");
    assert_eq!(clip.of_frame(60).to_string(), "00:09:00;02");
    assert_eq!(clip.frame_of(tc("00:09:00;02")).expect("tc"), 60);
    assert!(clip.frame_of(tc("00:09:00;00")).is_err(), "a dropped label");
    assert!(clip.frame_of(tc("00:09:00:02")).is_err(), "non-drop written for a drop clip");
    // Across midnight at 25: frame 0 at 23:59:59:00, frame 25 at 00:00:00:00.
    let night = ClipTimecode::new(tc("23:59:59:00"), rate(25, 1)).expect("a clip");
    assert_eq!(night.of_frame(25).to_string(), "00:00:00:00");
    assert_eq!(night.frame_of(tc("00:00:00:00")).expect("tc"), 25, "the day after the start");
    assert_eq!(night.frame_of(tc("23:59:59:00")).expect("tc"), 0);
    // A start that does not exist at the rate.
    assert!(ClipTimecode::new(tc("00:00:00:25"), rate(25, 1)).is_err());
}
