//! Tests of the player on a `ManualClock`: the right frame is due at each moment, events
//! come in order, `position` keeps to its limit, and errors change nothing.

use super::*;
use crate::clock::ManualClock;
use crate::command::{Seek, Window};
use crate::fixture::Manifest;

fn player() -> (Player, ManualClock) {
    let clock = ManualClock::new();
    (Player::new(Box::new(clock.clone())), clock)
}

fn open(name: &str, frame: Option<u64>, play: Option<bool>) -> Command {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip(name)).to_string_lossy().into_owned();
    Command::Open(Open { path, title: None, start_tc: None, frame: frame.map(FrameNumber), play })
}

/// A position of `25-g25.mp4`, whose tag starts at 10:00:00:00.
fn position(frame: u64, seconds: f64, rate: Rate) -> Event {
    let tc = format!("10:00:{:02}:{:02}", frame / 25, frame % 25);
    Event::Position(Position { frame: FrameNumber(frame), seconds, tc: Some(tc), rate })
}

fn state(state: PlayState) -> Event {
    Event::State { state }
}

fn kinds(events: &[Event]) -> Vec<&'static str> {
    events
        .iter()
        .map(|e| match e {
            Event::Opened(_) => "opened",
            Event::State { state: PlayState::Playing } => "playing",
            Event::State { state: PlayState::Paused } => "paused",
            Event::State { state: PlayState::Ended } => "ended",
            Event::Position(_) => "position",
            Event::Closed => "closed",
            _ => "other",
        })
        .collect()
}

#[test]
fn opening_gives_opened_then_paused_at_frame_0() {
    let (mut p, _) = player();
    let events = p.apply(&open("25-g25.mp4", None, None)).expect("opens");
    assert_eq!(kinds(&events), ["opened", "paused", "position"]);
    assert_eq!(events[2], position(0, 0.0, Rate::Pause));
    assert_eq!((p.frame(), p.state()), (Some(FrameNumber(0)), PlayState::Paused));
}

#[test]
fn opening_past_the_last_frame_clamps_and_says_so() {
    let (mut p, _) = player();
    let events = p.apply(&open("25-g25.mp4", Some(999), None)).expect("opens");
    assert_eq!(events[2], position(149, 149.0 / 25.0, Rate::Pause));
}

#[test]
fn open_with_play_starts_playing() {
    let (mut p, _) = player();
    let events = p.apply(&open("25-g25.mp4", Some(10), Some(true))).expect("opens");
    assert_eq!(kinds(&events), ["opened", "playing", "position"]);
    assert_eq!(events[2], position(10, 0.4, Rate::Forward1));
}

#[test]
fn each_frame_is_due_when_its_time_comes() {
    let (mut p, clock) = player();
    p.apply(&open("25-g25.mp4", None, Some(true))).expect("opens");
    for n in 1..=100 {
        clock.advance(Duration::from_millis(40));
        p.tick();
        assert_eq!(p.frame(), Some(FrameNumber(n)), "after {n} × 40 ms");
    }
    let (mut p, clock) = player();
    p.apply(&open("2997-g30.mp4", None, Some(true))).expect("opens");
    clock.advance(Duration::from_millis(1000));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(29)), "frame 30 is not due before 1.001 s");
    clock.advance(Duration::from_millis(1));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(30)));
}

#[test]
fn position_goes_out_at_most_ten_times_a_second_while_playing() {
    let (mut p, clock) = player();
    p.apply(&open("5994-g60.mp4", None, Some(true))).expect("opens");
    let mut positions = 0;
    for _ in 0..200 {
        clock.advance(Duration::from_millis(10));
        positions += p.tick().iter().filter(|e| matches!(e, Event::Position(_))).count();
    }
    assert!((19..=20).contains(&positions), "{positions} in 2 s");
}

#[test]
fn pause_stops_on_the_frame_due_and_play_goes_on_from_it() {
    let (mut p, clock) = player();
    p.apply(&open("25-g25.mp4", None, Some(true))).expect("opens");
    clock.advance(Duration::from_millis(1010));
    let events = p.apply(&Command::Pause).expect("pauses");
    assert_eq!(events, [state(PlayState::Paused), position(25, 1.0, Rate::Pause)]);
    clock.advance(Duration::from_secs(5));
    assert!(p.tick().is_empty(), "nothing moves while paused");
    let events = p.apply(&Command::Toggle).expect("plays");
    assert_eq!(events, [state(PlayState::Playing), position(25, 1.0, Rate::Forward1)]);
    clock.advance(Duration::from_millis(40));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(26)));
    assert_eq!(p.apply(&Command::Rate { value: Rate::Pause }).expect("pauses")[0], state(PlayState::Paused));
    assert!(p.apply(&Command::Pause).expect("still paused").is_empty(), "no change, no events");
}

#[test]
fn the_end_is_the_last_frame_and_play_starts_again_from_0() {
    let (mut p, clock) = player();
    p.apply(&open("25-g25.mp4", None, Some(true))).expect("opens");
    clock.advance(Duration::from_secs(10));
    let events = p.tick();
    assert_eq!(events, [position(149, 149.0 / 25.0, Rate::Pause), state(PlayState::Ended)]);
    assert!(p.tick().is_empty());
    let events = p.apply(&Command::Play).expect("plays");
    assert_eq!(events, [state(PlayState::Playing), position(0, 0.0, Rate::Forward1)]);
}

#[test]
fn errors_change_nothing() {
    let (mut p, _) = player();
    assert_eq!(p.apply(&Command::Play).expect_err("no clip").code(), ErrorCode::BadValue);
    p.apply(&open("25-g25.mp4", Some(5), None)).expect("opens");
    let missing = Command::Open(Open {
        path: "/nonexistent/A001.mp4".into(),
        title: None,
        start_tc: None,
        frame: None,
        play: Some(true),
    });
    assert_eq!(p.apply(&missing).expect_err("missing").code(), ErrorCode::NotFound);
    let both = Command::Seek(Seek { frame: Some(FrameNumber(1)), seconds: Some(1.0), tc: None });
    assert_eq!(p.apply(&both).expect_err("two targets").code(), ErrorCode::BadValue);
    assert_eq!(p.apply(&Command::Window(Window { fullscreen: Some(true), size: None })).expect("the loop's"), []);
    assert_eq!((p.frame(), p.state()), (Some(FrameNumber(5)), PlayState::Paused), "the clip stays as it was");
}

#[test]
fn close_leaves_no_clip() {
    let (mut p, _) = player();
    p.apply(&open("25-g25.mp4", None, Some(true))).expect("opens");
    assert_eq!(p.apply(&Command::Close).expect("closes"), [Event::Closed]);
    assert_eq!((p.frame(), p.media().is_none()), (None, true));
}

#[test]
fn audio_is_kept_from_one_open_to_the_next_and_checked_against_the_clip() {
    use crate::command::{Audio, ChannelMap, FlatChannel};
    let (mut player, _clock) = player();
    let choose = |channels: &[u32], mute| {
        Command::Audio(Audio {
            channels: Some(channels.iter().map(|&c| FlatChannel(c)).collect()),
            map: Some(ChannelMap::Lr),
            volume: None,
            mute,
        })
    };
    // No clip: any channel may be chosen, for the clip to come.
    player.apply(&choose(&[0, 7], None)).expect("kept for later");
    assert_eq!(player.sound().channels, Some(vec![FlatChannel(0), FlatChannel(7)]));
    player.apply(&open("mono4.mp4", None, None)).expect("opens");
    let e = player.apply(&choose(&[0, 4], None)).expect_err("mono4 has channels 0 to 3");
    assert_eq!(e.code(), ErrorCode::BadValue);
    assert_eq!(player.sound().channels, Some(vec![FlatChannel(0), FlatChannel(7)]), "an error changes nothing");
    player.apply(&choose(&[3, 1], Some(true))).expect("in range");
    assert!(player.sound().mute);
    assert_eq!(player.sound().map, ChannelMap::Lr);
    player.apply(&open("25-g1.mp4", None, None)).expect("opens");
    assert!(player.sound().mute, "kept across open");
    assert_eq!(player.sound().channels, Some(vec![FlatChannel(3), FlatChannel(1)]));
}

/// The frames `position` events name, and the player's frame after.
fn frames_in(events: &[Event]) -> Vec<u64> {
    events.iter().filter_map(|e| if let Event::Position(p) = e { Some(p.frame.0) } else { None }).collect()
}

#[test]
fn sound_is_the_master_clock_while_it_plays_and_hand_over_makes_no_jump() {
    use crate::clock::ManualSoundClock;
    let (mut p, mono) = player();
    let sound = ManualSoundClock::new();
    p.set_sound_clock(Box::new(sound.clone()));
    p.apply(&open("25-g25.mp4", None, Some(true))).expect("opens");
    // No sound yet (the thread is starting): the monotonic clock carries the picture.
    mono.advance(Duration::from_secs(1));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(25)));
    // Sound arrives a little behind: the picture waits, it never goes back.
    sound.restart();
    sound.set(Some(Duration::from_millis(900)));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(25)), "no jump back to frame 22");
    // Then sound is the master: the monotonic clock no longer moves the picture.
    sound.set(Some(Duration::from_secs(2)));
    mono.advance(Duration::from_secs(10));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(50)));
    // Hand-over on mute: the monotonic clock takes over from frame 50, now, with no jump.
    p.apply(&Command::Audio(Audio { channels: None, map: None, volume: None, mute: Some(true) })).expect("mute");
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(50)), "the hand-over itself moves nothing");
    mono.advance(Duration::from_millis(480));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(62)), "12 frames in 480 ms from the hand-over");
    // Unmuted: sound is the master again; it stayed on its own clock meanwhile.
    sound.set(Some(Duration::from_millis(2600)));
    p.apply(&Command::Audio(Audio { channels: None, map: None, volume: None, mute: Some(false) })).expect("unmute");
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(65)));
    // Pause hands over too: the frame due comes from sound, then stays.
    sound.set(Some(Duration::from_millis(3000)));
    let events = p.apply(&Command::Pause).expect("pause");
    assert_eq!(frames_in(&events), [75]);
    sound.set(None);
    mono.advance(Duration::from_secs(5));
    assert!(p.tick().is_empty());
    assert_eq!(p.frame(), Some(FrameNumber(75)));
}

#[test]
fn the_end_comes_from_the_sound_clock_too() {
    use crate::clock::ManualSoundClock;
    let (mut p, _mono) = player();
    let sound = ManualSoundClock::new();
    p.set_sound_clock(Box::new(sound.clone()));
    p.apply(&open("25-g25.mp4", None, Some(true))).expect("opens");
    sound.restart();
    sound.set(Some(Duration::from_secs(7)));
    let events = p.tick();
    assert_eq!(kinds(&events), ["position", "ended"]);
    assert_eq!(p.frame(), Some(FrameNumber(149)));
}

fn seek_frame(frame: u64) -> Command {
    Command::Seek(Seek { frame: Some(FrameNumber(frame)), seconds: None, tc: None })
}

#[test]
fn seek_goes_there_paused_or_playing_and_clamps_past_the_end() {
    let (mut p, mono) = player();
    p.apply(&open("25-g25.mp4", None, None)).expect("opens");
    let events = p.apply(&seek_frame(40)).expect("seek");
    assert_eq!(frames_in(&events), [40]);
    assert_eq!(p.state(), PlayState::Paused);
    let events = p.apply(&Command::Seek(Seek { frame: None, seconds: Some(2.0), tc: None })).expect("seek");
    assert_eq!(frames_in(&events), [50]);
    let events = p.apply(&seek_frame(10_000)).expect("seek");
    assert_eq!(frames_in(&events), [149], "clamped to the last frame");
    // Playing: play goes on from the new frame.
    p.apply(&seek_frame(0)).expect("seek");
    p.apply(&Command::Play).expect("play");
    mono.advance(Duration::from_secs(1));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(25)));
    let events = p.apply(&seek_frame(100)).expect("seek");
    assert_eq!(frames_in(&events), [100]);
    assert_eq!(p.state(), PlayState::Playing);
    mono.advance(Duration::from_millis(400));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(110)));
    // After the end, a seek pauses there.
    mono.advance(Duration::from_secs(10));
    p.tick();
    assert_eq!(p.state(), PlayState::Ended);
    p.apply(&seek_frame(5)).expect("seek");
    assert_eq!(p.state(), PlayState::Paused);
    assert_eq!(p.frame(), Some(FrameNumber(5)));
}

#[test]
fn seek_refuses_bad_targets_and_changes_nothing() {
    let (mut p, _) = player();
    assert_eq!(p.apply(&seek_frame(3)).expect_err("no clip").code(), ErrorCode::BadValue);
    p.apply(&open("25-g25.mp4", Some(7), None)).expect("opens");
    let bad = [
        Command::Seek(Seek { frame: None, seconds: Some(-1.0), tc: None }),
        Command::Seek(Seek { frame: Some(FrameNumber(1)), seconds: Some(1.0), tc: None }),
        Command::Seek(Seek { frame: None, seconds: None, tc: None }),
    ];
    for command in &bad {
        assert_eq!(p.apply(command).expect_err("bad").code(), ErrorCode::BadValue);
        assert_eq!(p.frame(), Some(FrameNumber(7)));
    }
}

#[test]
fn after_a_seek_while_playing_the_old_sound_position_is_not_followed() {
    use crate::clock::ManualSoundClock;
    let (mut p, mono) = player();
    let sound = ManualSoundClock::new();
    p.set_sound_clock(Box::new(sound.clone()));
    p.apply(&open("25-g25.mp4", None, Some(true))).expect("opens");
    sound.restart();
    sound.set(Some(Duration::from_secs(4)));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(100)));
    // Back to frame 25: sound still says 4 s until it has started again.
    p.apply(&seek_frame(25)).expect("seek");
    mono.advance(Duration::from_millis(200));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(30)), "the monotonic clock, not the stale sound");
    // The sound thread starts again from 1 s: followed from then on.
    sound.restart();
    sound.set(Some(Duration::from_millis(1240)));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(31)));
}

#[test]
fn step_pauses_first_moves_by_frames_and_stops_at_both_ends() {
    let (mut p, mono) = player();
    assert_eq!(p.apply(&Command::Step { frames: 1 }).expect_err("no clip").code(), ErrorCode::BadValue);
    p.apply(&open("25-g25.mp4", None, Some(true))).expect("opens");
    mono.advance(Duration::from_secs(1));
    p.tick();
    let events = p.apply(&Command::Step { frames: 1 }).expect("step");
    assert_eq!(kinds(&events), ["paused", "position"], "pauses first");
    assert_eq!(frames_in(&events), [26]);
    assert_eq!(p.state(), PlayState::Paused);
    assert_eq!(frames_in(&p.apply(&Command::Step { frames: -25 }).expect("step")), [1]);
    assert_eq!(frames_in(&p.apply(&Command::Step { frames: -5 }).expect("step")), [0], "clamped at 0");
    assert_eq!(frames_in(&p.apply(&Command::Step { frames: 1000 }).expect("step")), [149], "clamped at the last");
    assert_eq!(frames_in(&p.apply(&Command::Step { frames: 1 }).expect("step")), [149]);
    // After the end: a step back from the last frame.
    p.apply(&Command::Play).expect("play");
    mono.advance(Duration::from_secs(10));
    p.tick();
    assert_eq!(p.state(), PlayState::Ended);
    assert_eq!(frames_in(&p.apply(&Command::Step { frames: -1 }).expect("step")), [148]);
    assert_eq!(p.state(), PlayState::Paused);
    mono.advance(Duration::from_secs(1));
    assert!(p.tick().is_empty(), "paused stays");
}

fn rate(value: Rate) -> Command {
    Command::Rate { value }
}

#[test]
fn shuttle_forward_skips_frames_and_never_falls_behind_the_clock() {
    use crate::clock::ManualSoundClock;
    let (mut p, mono) = player();
    let sound = ManualSoundClock::new();
    p.set_sound_clock(Box::new(sound.clone()));
    p.apply(&open("50-g50.mp4", None, None)).expect("opens");
    // From pause: 4× starts playing.
    let events = p.apply(&rate(Rate::Forward4)).expect("4x");
    assert_eq!(kinds(&events), ["playing", "position"]);
    assert_eq!(p.rate(), Rate::Forward4);
    let mut shown = vec![0];
    for _ in 0..25 {
        // A refresh every 20 ms: at 4× that is 4 frames of 50 fps each time.
        mono.advance(Duration::from_millis(20));
        p.tick();
        shown.push(p.frame().expect("open").0);
    }
    assert_eq!(shown, (0..=100).step_by(4).collect::<Vec<_>>(), "4 frames a refresh, in order");
    // Sound says otherwise: ignored above 1×.
    sound.restart();
    sound.set(Some(Duration::from_secs(1)));
    mono.advance(Duration::from_millis(20));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(104)), "the monotonic clock at 4×, not sound");
    // 8× from here: 8 frames a refresh, from 104.
    let events = p.apply(&rate(Rate::Forward8)).expect("8x");
    assert_eq!(kinds(&events), ["position"], "already playing: no state change");
    mono.advance(Duration::from_millis(20));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(112)));
    // Back to 1×: play goes on from here at the clock's pace.
    p.apply(&rate(Rate::Forward1)).expect("1x");
    assert_eq!(p.rate(), Rate::Forward1);
    mono.advance(Duration::from_millis(20));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(113)));
    // Rate 0 pauses; 2 again from pause.
    let events = p.apply(&rate(Rate::Pause)).expect("pause");
    assert_eq!(kinds(&events), ["paused", "position"]);
    assert_eq!(p.rate(), Rate::Pause);
    p.apply(&rate(Rate::Forward2)).expect("2x");
    mono.advance(Duration::from_millis(100));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(123)));
    // 8× reaches the end; after it, 2× starts from 0.
    p.apply(&rate(Rate::Forward8)).expect("8x");
    mono.advance(Duration::from_secs(60));
    let events = p.tick();
    assert_eq!(kinds(&events), ["position", "ended"]);
    assert_eq!(p.rate(), Rate::Pause);
    let events = p.apply(&rate(Rate::Forward2)).expect("2x");
    assert_eq!(frames_in(&events), [0]);
}

#[test]
fn position_names_the_rate() {
    let (mut p, mono) = player();
    p.apply(&open("25-g25.mp4", None, None)).expect("opens");
    let events = p.apply(&rate(Rate::Forward8)).expect("8x");
    let Some(Event::Position(position)) = events.last() else { panic!("a position") };
    assert_eq!(position.rate, Rate::Forward8);
    mono.advance(Duration::from_millis(400));
    let events = p.tick();
    let Some(Event::Position(position)) = events.last() else { panic!("a position") };
    assert_eq!(position.rate, Rate::Forward8);
    assert_eq!(position.frame, FrameNumber(80), "8 times 10 frames");
    mono.advance(Duration::from_secs(1));
    let events = p.tick();
    let Some(Event::Position(position)) = events.first() else { panic!("a position") };
    assert_eq!(position.frame, FrameNumber(149), "the last frame, then ended");
    assert_eq!(position.rate, Rate::Pause, "at the end nothing moves");
}

#[test]
fn timecode_comes_from_the_tag_else_start_tc_else_none() {
    let (mut p, _) = player();
    // A tag: 10:00:00:00 at 25.
    let events = p.apply(&open("25-g25.mp4", Some(30), None)).expect("opens");
    let Some(Event::Position(position)) = events.last() else { panic!("a position") };
    assert_eq!(position.tc.as_deref(), Some("10:00:01:05"));
    // A drop-frame tag at 29.97: 00:08:58;00; frame 60 is 00:09:00;02.
    let events = p.apply(&open("2997-g30.mp4", Some(60), None)).expect("opens");
    let Some(Event::Position(position)) = events.last() else { panic!("a position") };
    assert_eq!(position.tc.as_deref(), Some("00:09:00;02"));
    // No tag: none, or the host's start_tc.
    let events = p.apply(&open("colour-bt709.mp4", Some(5), None)).expect("opens");
    let Some(Event::Position(position)) = events.last() else { panic!("a position") };
    assert_eq!(position.tc, None);
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("colour-bt709.mp4")).to_string_lossy().into_owned();
    let with_start = |start_tc: &str| {
        Command::Open(Open {
            path: path.clone(),
            title: None,
            start_tc: Some(start_tc.into()),
            frame: Some(FrameNumber(5)),
            play: None,
        })
    };
    let events = p.apply(&with_start("01:00:00:00")).expect("opens");
    let Some(Event::Position(position)) = events.last() else { panic!("a position") };
    assert_eq!(position.tc.as_deref(), Some("01:00:00:05"));
    // A start_tc that will not do: the host's bad_value, and the clip before stays open.
    let e = p.apply(&with_start("01:00:00;00")).expect_err("drop-frame at 25");
    assert_eq!(e.code(), ErrorCode::BadValue);
    let e = p.apply(&with_start("nonsense")).expect_err("not a timecode");
    assert_eq!(e.code(), ErrorCode::BadValue);
    assert_eq!(p.frame(), Some(FrameNumber(5)));
    // The tag wins over start_tc.
    let manifest_path = manifest.path_of(manifest.clip("25-g25.mp4")).to_string_lossy().into_owned();
    let both = Command::Open(Open {
        path: manifest_path,
        title: None,
        start_tc: Some("01:00:00:00".into()),
        frame: None,
        play: None,
    });
    let events = p.apply(&both).expect("opens");
    let Some(Event::Position(position)) = events.last() else { panic!("a position") };
    assert_eq!(position.tc.as_deref(), Some("10:00:00:00"));
}

#[test]
fn seek_by_timecode() {
    let (mut p, _) = player();
    p.apply(&open("2997-g30.mp4", None, None)).expect("opens");
    let seek_tc = |text: &str| Command::Seek(Seek { frame: None, seconds: None, tc: Some(text.into()) });
    assert_eq!(frames_in(&p.apply(&seek_tc("00:09:00;02")).expect("seek")), [60]);
    assert_eq!(frames_in(&p.apply(&seek_tc("00:08:58;00")).expect("seek")), [0]);
    assert_eq!(p.apply(&seek_tc("00:09:00;00")).expect_err("dropped").code(), ErrorCode::BadValue);
    assert_eq!(p.apply(&seek_tc("00:09:00:02")).expect_err("non-drop mark").code(), ErrorCode::BadValue);
    assert_eq!(p.apply(&seek_tc("9:00:00;02")).expect_err("not a timecode").code(), ErrorCode::BadValue);
    // Past the end: the last frame, as any seek.
    assert_eq!(frames_in(&p.apply(&seek_tc("00:10:00;00")).expect("seek")), [179]);
    // A clip with no timecode cannot be sought by it.
    p.apply(&open("colour-bt709.mp4", None, None)).expect("opens");
    assert_eq!(p.apply(&seek_tc("00:00:01:00")).expect_err("no timecode").code(), ErrorCode::BadValue);
}

#[test]
fn the_readout_follows_the_frame_the_title_and_the_overlay_switch() {
    let (mut p, _) = player();
    assert_eq!(p.readout(), None, "no clip");
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g25.mp4")).to_string_lossy().into_owned();
    let titled = Command::Open(Open {
        path,
        title: Some("Ñandú Été".into()),
        start_tc: None,
        frame: Some(FrameNumber(30)),
        play: None,
    });
    p.apply(&titled).expect("opens");
    let readout = p.readout().expect("a readout");
    assert_eq!(readout.tc.as_deref(), Some("10:00:01:05"));
    assert_eq!((readout.frame, readout.frames, readout.seconds), (FrameNumber(30), 150, 1.2));
    assert_eq!((readout.state, readout.rate), (PlayState::Paused, Rate::Pause));
    assert_eq!(readout.title.as_deref(), Some("Ñandú Été"));
    // Playing at 4×: the rate shows.
    p.apply(&rate(Rate::Forward4)).expect("4x");
    let readout = p.readout().expect("a readout");
    assert_eq!((readout.state, readout.rate), (PlayState::Playing, Rate::Forward4));
    // overlay renames, and hides.
    p.apply(&Command::Overlay { on: true, title: Some("Renamed".into()) }).expect("overlay");
    assert_eq!(p.readout().expect("a readout").title.as_deref(), Some("Renamed"));
    assert_eq!(p.apply(&Command::Overlay { on: false, title: None }).expect("overlay"), []);
    assert_eq!(p.readout(), None, "hidden");
    assert_eq!(p.overlay_shown(), Overlay::Hidden);
    // Hidden stays hidden across clips; the title is the new clip's.
    p.apply(&open("colour-bt709.mp4", None, None)).expect("opens");
    assert_eq!(p.readout(), None);
    p.apply(&Command::Overlay { on: true, title: None }).expect("overlay");
    let readout = p.readout().expect("a readout");
    assert_eq!((readout.tc, readout.title), (None, None));
    assert_eq!(p.overlay_shown(), Overlay::Shown);
}

#[test]
fn looping_the_frame_after_the_last_is_frame_0_with_no_gap_in_the_clock() {
    let (mut p, clock) = player();
    assert_eq!(p.apply(&Command::Loop { on: true }).expect("loop"), [], "a setting: no events, kept for the clip");
    assert_eq!(p.looping(), Looping::On);
    p.apply(&open("25-g25.mp4", None, Some(true))).expect("opens");
    // 150 frames at 25: 6 s. At 6.2 s the frame due is 155, which is frame 5 of the next round.
    clock.advance(Duration::from_millis(6200));
    let events = p.tick();
    assert_eq!(events, [position(5, 0.2, Rate::Forward1)]);
    assert_eq!(p.state(), PlayState::Playing);
    assert!(p.take_wrapped(), "sound starts again from the picture");
    assert!(!p.take_wrapped(), "once");
    // The clock runs on: 0.8 s later it is frame 25.
    clock.advance(Duration::from_millis(800));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(25)));
    // Two rounds at once wrap too.
    clock.advance(Duration::from_millis(12_000));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(25)));
    // At 4× from frame 25: 2 s is 200 frames on, which is frame 75 of the next round.
    p.apply(&rate(Rate::Forward4)).expect("4x");
    clock.advance(Duration::from_millis(2000));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(75)));
    assert!(p.take_wrapped());
    // Off again: the next round ends.
    p.apply(&Command::Loop { on: false }).expect("loop");
    clock.advance(Duration::from_secs(10));
    assert_eq!(kinds(&p.tick()), ["position", "ended"]);
    assert!(!p.take_wrapped());
}

#[test]
fn looping_turned_on_after_the_end_waits_for_play() {
    let (mut p, clock) = player();
    p.apply(&open("25-g25.mp4", None, Some(true))).expect("opens");
    clock.advance(Duration::from_secs(10));
    assert_eq!(kinds(&p.tick()), ["position", "ended"]);
    p.apply(&Command::Loop { on: true }).expect("loop");
    clock.advance(Duration::from_secs(1));
    assert!(p.tick().is_empty());
    assert_eq!(p.state(), PlayState::Ended);
    let events = p.apply(&Command::Play).expect("plays");
    assert_eq!(frames_in(&events), [0]);
    clock.advance(Duration::from_millis(6040));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(1)), "round again");
}

#[test]
fn reverse_plays_backwards_at_1x_and_2x_and_pauses_at_frame_0() {
    let (mut p, clock) = player();
    p.apply(&open("25-g25.mp4", Some(50), None)).expect("opens");
    let events = p.apply(&rate(Rate::Back1)).expect("-1x");
    assert_eq!(events, [state(PlayState::Playing), position(50, 2.0, Rate::Back1)]);
    assert_eq!(p.rate(), Rate::Back1);
    // A second later, 25 frames back.
    clock.advance(Duration::from_secs(1));
    assert_eq!(frames_in(&p.tick()), [25]);
    // -2x from here: two frames a tick of 40 ms.
    let events = p.apply(&rate(Rate::Back2)).expect("-2x");
    assert_eq!(kinds(&events), ["position"], "already playing: no state event");
    clock.advance(Duration::from_millis(40));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(23)));
    clock.advance(Duration::from_millis(40));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(21)));
    // Through frame 0: paused there, rate 0.
    clock.advance(Duration::from_secs(1));
    let events = p.tick();
    assert_eq!(events, [position(0, 0.0, Rate::Pause), state(PlayState::Paused)]);
    assert_eq!((p.state(), p.rate()), (PlayState::Paused, Rate::Pause));
    assert!(p.tick().is_empty());
    // Reverse from frame 0: from the last frame, as play after the end is from frame 0.
    let events = p.apply(&rate(Rate::Back1)).expect("-1x");
    assert_eq!(frames_in(&events), [149]);
    // Forward again from here.
    let events = p.apply(&rate(Rate::Forward1)).expect("1x");
    assert_eq!(kinds(&events), ["position"]);
    clock.advance(Duration::from_secs(1));
    assert_eq!(kinds(&p.tick()), ["position", "ended"]);
    // Reverse after the end: from the last frame, backwards.
    let events = p.apply(&rate(Rate::Back1)).expect("-1x");
    assert_eq!(frames_in(&events), [149]);
    clock.advance(Duration::from_millis(400));
    assert_eq!(frames_in(&p.tick()), [139]);
}

#[test]
fn reverse_with_loop_goes_round_to_the_last_frame() {
    let (mut p, clock) = player();
    p.apply(&Command::Loop { on: true }).expect("loop");
    p.apply(&open("25-g25.mp4", Some(10), None)).expect("opens");
    p.apply(&rate(Rate::Back1)).expect("-1x");
    // 10 frames back is frame 0; 15 more are frames 149 down to 135.
    clock.advance(Duration::from_secs(1));
    assert_eq!(frames_in(&p.tick()), [135]);
    assert_eq!(p.state(), PlayState::Playing);
    assert!(p.take_wrapped());
    clock.advance(Duration::from_millis(40));
    p.tick();
    assert_eq!(p.frame(), Some(FrameNumber(134)));
}
