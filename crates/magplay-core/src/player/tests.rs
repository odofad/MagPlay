//! Tests of the player on a `ManualClock`: the right frame is due at each moment, events
//! come in order, `position` keeps to its limit, and errors change nothing.

use super::*;
use crate::clock::ManualClock;
use crate::command::Seek;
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

fn position(frame: u64, seconds: f64, rate: Rate) -> Event {
    Event::Position(Position { frame: FrameNumber(frame), seconds, tc: None, rate })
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
    let seek = Command::Seek(Seek { frame: Some(FrameNumber(9)), seconds: None, tc: None });
    assert_eq!(p.apply(&seek).expect_err("not built").code(), ErrorCode::BadCommand);
    assert_eq!(p.apply(&Command::Rate { value: Rate::Forward2 }).expect_err("not built").code(), ErrorCode::BadCommand);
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
