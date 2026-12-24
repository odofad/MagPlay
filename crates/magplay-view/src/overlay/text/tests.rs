use super::*;
use magplay_core::time::FrameNumber;

fn readout() -> Readout {
    Readout {
        tc: Some("10:00:01:05".into()),
        frame: FrameNumber(30),
        frames: 150,
        seconds: 1.2,
        state: PlayState::Paused,
        rate: Rate::Pause,
        title: Some("Ñandú Été".into()),
    }
}

fn typesetter() -> Typesetter {
    let bytes = std::fs::read(FONT_PATH).unwrap_or_else(|e| panic!("{FONT_PATH}: {e} (install fonts-dejavu-core)"));
    Typesetter::new(bytes).expect("a font")
}

#[test]
fn the_lines_are_timecode_frame_time_speed_and_title() {
    assert_eq!(
        lines_of(&readout(), Lines::All),
        ["10:00:01:05", "frame 30 / 150", "0:00:01.20", "paused", "Ñandú Été"]
    );
    let mut playing = readout();
    playing.tc = None;
    playing.title = None;
    playing.state = PlayState::Playing;
    playing.rate = Rate::Forward4;
    playing.seconds = 3661.015;
    assert_eq!(lines_of(&playing, Lines::All), ["frame 30 / 150", "1:01:01.02", "4×"]);
    let mut ended = readout();
    ended.state = PlayState::Ended;
    assert_eq!(lines_of(&ended, Lines::All)[3], "end");
}

#[test]
fn a_small_window_gets_the_timecode_or_the_frame_and_the_speed() {
    assert_eq!(lines_of(&readout(), Lines::Few), ["10:00:01:05", "paused"]);
    let mut no_tc = readout();
    no_tc.tc = None;
    assert_eq!(lines_of(&no_tc, Lines::Few), ["frame 30 / 150", "paused"]);
    assert_eq!(Lines::for_height(90), Lines::Few);
    assert_eq!(Lines::for_height(179), Lines::Few);
    assert_eq!(Lines::for_height(180), Lines::All, "the owner's line: about 180 px");
    assert_eq!(Lines::for_height(360), Lines::All);
}

#[test]
fn the_text_size_follows_the_window_between_9_and_32() {
    assert!((px_of(90) - 9.0).abs() < f32::EPSILON, "the smallest window");
    assert!((px_of(360) - 22.5).abs() < f32::EPSILON);
    assert!((px_of(1080) - 32.0).abs() < f32::EPSILON);
    assert!((px_of(2160) - 32.0).abs() < f32::EPSILON, "no bigger");
}

#[test]
fn a_block_has_dark_ground_white_text_and_grows_with_its_lines() {
    let mut t = typesetter();
    let one = t.block(20.0, &["10:00:01:05".to_string()], 4096);
    assert!(one.width > 100 && one.width < 200, "eleven mono glyphs at 20 px: {}", one.width);
    assert!(one.height >= 20 && one.height <= 50, "{}", one.height);
    assert_eq!(one.rgba.len(), (one.width * one.height * 4) as usize);
    // The corner is ground: dark, GROUND opaque.
    assert_eq!(&one.rgba[..4], &[0, 0, 0, 153]);
    // Somewhere there is full white text.
    assert!(one.rgba.chunks(4).any(|p| p == [255, 255, 255, 255]), "no white pixel");
    let two = t.block(20.0, &["10:00:01:05".to_string(), "x".to_string()], 4096);
    assert_eq!(two.width, one.width, "the widest line sets the width");
    assert!(two.height > one.height);
    let accented = t.block(20.0, &["Ñandú Été".to_string()], 4096);
    assert!(accented.rgba.chunks(4).filter(|p| p[0] > 200).count() > 50, "accented letters drawn");
    assert_eq!(t.block(20.0, &[], 4096).rgba.len(), 0);
}

#[test]
fn glyphs_are_drawn_once_per_size() {
    let mut t = typesetter();
    t.block(12.0, &["aaa bbb".to_string()], 4096);
    assert_eq!(t.cache.len(), 3, "a, b and space");
    t.block(12.0, &["abab".to_string()], 4096);
    assert_eq!(t.cache.len(), 3);
    t.block(24.0, &["a".to_string()], 4096);
    assert_eq!(t.cache.len(), 4);
}

#[test]
fn a_bad_font_is_refused() {
    assert!(Typesetter::new(vec![0; 16]).is_err());
}

#[test]
fn a_line_longer_than_the_window_is_cut_to_what_fits_and_costs_only_those_glyphs() {
    let mut t = typesetter();
    let long: String = (0..60_000).map(|i| char::from_u32(0x4E00 + (i % 20_000)).unwrap_or('x')).collect();
    let block = t.block(20.0, &[long.clone(), "short".to_string()], 640);
    assert!(block.width <= 640 && block.width > 600, "{}", block.width);
    assert!(t.cache.len() < 100, "{} glyphs drawn for a line that shows about 30", t.cache.len());
    // Nothing fits in no room: a block of the padding alone, not a panic.
    let none = t.block(20.0, &[long], 1);
    assert!(none.width <= 20, "{}", none.width);
}
