use super::*;
use magplay_core::command::key::{Modifier, NamedKey};
use magplay_core::command::Id;
use magplay_view::window::Fresh;
use std::io::Write;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("lock").extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Runs the loop on `lines` (then `end`) and gives what it wrote, an event a line.
fn run_lines(lines: &[&str], end: Input) -> (Ended, Vec<Event>) {
    let (sender, receiver): (Sender<Input>, _) = mpsc::channel();
    for line in lines {
        sender.send(Input::Line(line.as_bytes().to_vec())).expect("send");
    }
    sender.send(end).expect("send");
    // Dropped, so the loop ends after the last input even when that is not `Closed`.
    drop(sender);
    let shared = Shared::default();
    let ended = run_on(
        &receiver,
        &mut Writer::to(Box::new(shared.clone())),
        hello(Backend::Vulkan, Drawing::Gpu),
        &NoScreen,
        Box::new(magplay_core::clock::ManualClock::new()),
        None,
        None,
    );
    let text = String::from_utf8(shared.0.lock().expect("lock").clone()).expect("utf-8");
    (ended, text.lines().map(|l| serde_json::from_str(l).expect("an event")).collect())
}

#[test]
fn hello_comes_first_with_how_the_window_draws() {
    let (_, events) = run_lines(&[], Input::Closed);
    assert_eq!(events, [Event::Hello(hello(Backend::Vulkan, Drawing::Gpu))]);
}

#[test]
fn a_commands_events_come_before_its_ok() {
    let (_, events) = run_lines(&[r#"{"cmd":"close","id":1}"#], Input::Closed);
    assert_eq!(events[1..], [Event::Closed, Event::Ok { id: Id::Number(1) }]);
}

#[test]
fn a_failed_command_gives_its_error_alone() {
    let (_, events) = run_lines(&[r#"{"cmd":"play","id":2}"#], Input::Closed);
    assert!(matches!(&events[1..], [Event::Error { id: Some(Id::Number(2)), .. }]));
}

#[test]
fn quit_is_answered_and_ends_the_loop_before_later_lines() {
    let (ended, events) = run_lines(&[r#"{"cmd":"quit","id":3}"#, r#"{"cmd":"close","id":4}"#], Input::Closed);
    assert_eq!(ended, Ended::Quit);
    assert_eq!(events[1..], [Event::Ok { id: Id::Number(3) }]);
}

#[test]
fn the_host_closing_its_side_ends_the_loop() {
    let (ended, _) = run_lines(&[], Input::Closed);
    assert_eq!(ended, Ended::HostGone);
}

#[test]
fn a_line_too_long_is_bad_command_without_an_id() {
    let (_, events) = run_lines(&[], Input::TooLong);
    assert!(matches!(&events[1..], [Event::Error { id: None, .. }]));
}

/// A screen that notes what it is asked to do.
#[derive(Default)]
struct Noted(Mutex<Vec<String>>);

impl Screen for Noted {
    fn show(&self, frame: Arc<VideoFrame>, _colour: Colour, fresh: Fresh) {
        let mark = if fresh == Fresh::Yes { " fresh" } else { "" };
        self.0.lock().expect("lock").push(format!("show {}{mark}", frame.number().0));
    }
    fn clear(&self) {
        self.0.lock().expect("lock").push("clear".into());
    }
    fn set_fullscreen(&self, full: FullScreen) {
        self.0.lock().expect("lock").push(format!("fullscreen {full:?}"));
    }
    fn set_muted(&self, muted: Muted) {
        self.0.lock().expect("lock").push(format!("muted {muted:?}"));
    }
    fn show_meters(&self, meters: Option<Arc<Meters>>) {
        self.0
            .lock()
            .expect("lock")
            .push(format!("meters {}", meters.map_or("none".to_string(), |m| m.count().to_string())));
    }
    fn set_frames_in_a_second(&self, frames: u32) {
        self.0.lock().expect("lock").push(format!("second {frames}"));
    }
    fn set_rate(&self, rate: Rate) {
        self.0.lock().expect("lock").push(format!("rate {rate:?}"));
    }
    fn set_own_keys(&self, keys: Vec<Key>) {
        self.0.lock().expect("lock").push(format!("own {}", keys.len()));
    }
    fn set_size(&self, size: WindowSize) {
        self.0.lock().expect("lock").push(format!("size {}x{}", size.width, size.height));
    }
    fn show_overlay(&self, shown: Overlay, readout: Option<Readout>) {
        let readout = readout.map_or("none".to_string(), |r| format!("frame {} {:?}", r.frame.0, r.state));
        self.0.lock().expect("lock").push(format!("overlay {shown:?} {readout}"));
    }
}

#[test]
fn a_clip_opened_paused_shows_its_frame_once_and_close_clears_it() {
    let manifest = magplay_core::fixture::Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g1.mp4"));
    let open = format!(r#"{{"cmd":"open","path":{},"frame":3}}"#, serde_json::to_string(&path).expect("path"));
    let screen = Noted::default();
    let player = Player::new(Box::new(magplay_core::clock::ManualClock::new()));
    let mut state = Loop {
        player,
        feed: None,
        screen: &screen,
        muted: Muted::Off,
        sound: None,
        choice: SoundChoice::default(),
        rate: Rate::Pause,
        overlay: (Overlay::Shown, None),
        fresh: Fresh::Yes,
    };
    let (events, _) = state.input(Input::Line(open.into_bytes()));
    state.follow(&events);
    // The decode thread brings frame 3 soon; nothing else moves, so it is shown once.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let shown = |screen: &Noted| screen.0.lock().expect("lock").iter().any(|n| n.starts_with("show "));
    while !shown(&screen) && std::time::Instant::now() < deadline {
        std::thread::yield_now();
        state.follow(&[]);
    }
    for _ in 0..100 {
        state.follow(&[]);
    }
    let (events, _) = state.input(Input::Line(br#"{"cmd":"close"}"#.to_vec()));
    state.follow(&events);
    assert_eq!(
        *screen.0.lock().expect("lock"),
        [
            "second 25",
            "meters none",
            "overlay Shown frame 3 Paused",
            "show 3 fresh",
            "clear",
            "meters none",
            "second 0",
            "overlay Shown none"
        ]
    );
}

#[test]
fn keys_go_the_same_way_as_lines_with_no_ok() {
    let window = |on| Command::Window(Window { fullscreen: Some(on), size: None });
    let (sender, receiver) = mpsc::channel();
    sender.send(Input::Own(window(true))).expect("send");
    let sized = Window { fullscreen: None, size: Some(WindowSize { width: 800, height: 450 }) };
    sender.send(Input::Own(Command::Window(sized))).expect("send");
    sender.send(Input::Own(Command::Toggle)).expect("send");
    // The host's keys: a key event each, no ok. keys from the host: the window is told.
    sender.send(Input::Key { key: Key::Char('b'), mods: vec![] }).expect("send");
    sender.send(Input::Line(br#"{"cmd":"keys","own":["Space","f"],"id":7}"#.to_vec())).expect("send");
    sender.send(Input::Key { key: Key::Named(NamedKey::Space), mods: vec![Modifier::Shift] }).expect("send");
    sender.send(Input::Closed).expect("send");
    let screen = Noted::default();
    let shared = Shared::default();
    let clock = Box::new(magplay_core::clock::ManualClock::new());
    run_on(
        &receiver,
        &mut Writer::to(Box::new(shared.clone())),
        hello(Backend::Gl, Drawing::Gpu),
        &screen,
        clock,
        None,
        None,
    );
    assert_eq!(*screen.0.lock().expect("lock"), ["fullscreen On", "size 800x450", "own 2"]);
    // Toggle with no clip is an error with no id; then the keys, then ok 7, then a key.
    let text = String::from_utf8(shared.0.lock().expect("lock").clone()).expect("utf-8");
    let events: Vec<Event> = text.lines().map(|l| serde_json::from_str(l).expect("event")).collect();
    assert!(matches!(&events[1], Event::Error { id: None, .. }));
    assert_eq!(
        events[2..],
        [
            Event::Key { key: Key::Char('b'), mods: vec![] },
            Event::Ok { id: Id::Number(7) },
            Event::Key { key: Key::Named(NamedKey::Space), mods: vec![Modifier::Shift] },
        ]
    );
}

#[test]
fn a_decode_failure_mid_clip_goes_to_the_host_once_with_the_clip_and_the_frame() {
    use magplay_core::error::{Error, ErrorCode};
    use magplay_core::player::feed::{FrameFeed, FrameSource, Opener};
    let manifest = magplay_core::fixture::Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g1.mp4"));
    let open = format!(r#"{{"cmd":"open","path":{},"frame":3}}"#, serde_json::to_string(&path).expect("path"));
    let screen = Noted::default();
    let player = Player::new(Box::new(magplay_core::clock::ManualClock::new()));
    let mut state = Loop {
        player,
        feed: None,
        screen: &screen,
        muted: Muted::Off,
        sound: None,
        choice: SoundChoice::default(),
        rate: Rate::Pause,
        overlay: (Overlay::Shown, None),
        fresh: Fresh::Yes,
    };
    let (events, _) = state.input(Input::Line(open.into_bytes()));
    state.follow(&events);
    // In place of the decode thread: a source that cannot start.
    let opener: Opener =
        Box::new(|_, _| Err::<Box<dyn FrameSource>, _>(Error::new(ErrorCode::DecodeFailed, "a test double")));
    let colour = state.feed.as_ref().expect("a feed").1;
    state.feed = Some((FrameFeed::new(opener), colour));
    state.follow(&[]);
    let first = state.failures();
    state.follow(&[]);
    assert!(state.failures().is_none(), "once");
    let Some(Event::Error { id: None, code: ErrorCode::DecodeFailed, path: Some(failed), frame: Some(frame), .. }) =
        first
    else {
        panic!("expected decode_failed with path and frame, got {first:?}");
    };
    assert_eq!(failed, path.to_string_lossy());
    assert_eq!(frame.0, 3);
}

#[test]
fn the_window_hears_of_mute_when_it_changes() {
    use magplay_core::command::Audio;
    let mute = |on| Input::Own(Command::Audio(Audio { channels: None, map: None, volume: None, mute: Some(on) }));
    let (sender, receiver) = mpsc::channel();
    sender.send(mute(true)).expect("send");
    sender.send(mute(true)).expect("send");
    sender.send(mute(false)).expect("send");
    sender.send(Input::Closed).expect("send");
    let screen = Noted::default();
    let clock = Box::new(magplay_core::clock::ManualClock::new());
    run_on(
        &receiver,
        &mut Writer::to(Box::new(Shared::default())),
        hello(Backend::Gl, Drawing::Gpu),
        &screen,
        clock,
        None,
        None,
    );
    assert_eq!(*screen.0.lock().expect("lock"), ["muted On", "muted Off"]);
}

#[test]
fn no_device_is_said_once_after_hello_and_magplay_plays_silent() {
    let no_device = Error::new(ErrorCode::NoDevice, "a test double: no sound output device; playing silent");
    let (sender, receiver) = mpsc::channel();
    sender.send(Input::Line(br#"{"cmd":"close","id":1}"#.to_vec())).expect("send");
    sender.send(Input::Closed).expect("send");
    let shared = Shared::default();
    let clock = Box::new(magplay_core::clock::ManualClock::new());
    let hello = hello(Backend::Gl, Drawing::Gpu);
    run_on(
        &receiver,
        &mut Writer::to(Box::new(shared.clone())),
        hello,
        &NoScreen,
        clock,
        None,
        Some(Event::error(None, &no_device)),
    );
    let text = String::from_utf8(shared.0.lock().expect("lock").clone()).expect("utf-8");
    let events: Vec<Event> = text.lines().map(|l| serde_json::from_str(l).expect("event")).collect();
    assert!(
        matches!(
            &events[..],
            [
                Event::Hello(_),
                Event::Error { id: None, code: ErrorCode::NoDevice, .. },
                Event::Closed,
                Event::Ok { .. }
            ]
        ),
        "{events:?}"
    );
}

#[test]
fn play_and_toggle_start_sound_from_the_frame_due_and_pausing_stops_it() {
    use magplay_core::sound::engine::SoundEngine;
    use magplay_core::sound::NullAudioSink;
    let (producer, consumer) = SoundEngine::ring_for(48_000);
    let sink = NullAudioSink::new(consumer, 48_000);
    let engine = SoundEngine::spawn(Box::new(sink.clone()), producer).expect("the sound thread");
    let manifest = magplay_core::fixture::Manifest::load();
    let path = manifest.path_of(manifest.clip("ch8.mp4"));
    let open =
        format!(r#"{{"cmd":"open","path":{},"frame":50,"play":true}}"#, serde_json::to_string(&path).expect("path"));
    let screen = Noted::default();
    let player = Player::new(Box::new(magplay_core::clock::ManualClock::new()));
    let mut state = Loop {
        player,
        feed: None,
        screen: &screen,
        muted: Muted::Off,
        sound: Some(engine),
        choice: SoundChoice::default(),
        rate: Rate::Pause,
        overlay: (Overlay::Shown, None),
        fresh: Fresh::Yes,
    };
    let (events, _) = state.input(Input::Line(open.into_bytes()));
    state.follow(&events);
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while sink.available() == 0 && std::time::Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert!(sink.available() > 0, "the sound thread fills the ring once play starts");
    let playhead = state.sound.as_ref().and_then(SoundEngine::playhead).expect("sound plays");
    assert!((playhead.as_secs_f64() - 2.0).abs() < 1e-6, "from frame 50 at 25 fps: {playhead:?}");
    let playing = |state: &Loop<'_>| state.sound.as_ref().and_then(SoundEngine::playhead).is_some();
    // By the host's lines, then by the key, which sends `toggle` both times.
    let line = |text: &str| Input::Line(text.as_bytes().to_vec());
    let inputs = [
        (line(r#"{"cmd":"pause"}"#), false),
        (line(r#"{"cmd":"play"}"#), true),
        (Input::Own(Command::Toggle), false),
        (Input::Own(Command::Toggle), true),
    ];
    for (nth, (input, want)) in inputs.into_iter().enumerate() {
        let (events, _) = state.input(input);
        state.follow(&events);
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while playing(&state) != want && std::time::Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert_eq!(playing(&state), want, "sound plays or not after input {nth}");
    }
}

#[test]
fn above_1x_sound_stops_and_the_window_hears_the_rate() {
    use magplay_core::sound::engine::SoundEngine;
    use magplay_core::sound::NullAudioSink;
    let (producer, consumer) = SoundEngine::ring_for(48_000);
    let sink = NullAudioSink::new(consumer, 48_000);
    let engine = SoundEngine::spawn(Box::new(sink.clone()), producer).expect("the sound thread");
    let manifest = magplay_core::fixture::Manifest::load();
    let path = manifest.path_of(manifest.clip("ch8.mp4"));
    let open = format!(r#"{{"cmd":"open","path":{},"play":true}}"#, serde_json::to_string(&path).expect("path"));
    let screen = Noted::default();
    let player = Player::new(Box::new(magplay_core::clock::ManualClock::new()));
    let mut state = Loop {
        player,
        feed: None,
        screen: &screen,
        muted: Muted::Off,
        sound: Some(engine),
        choice: SoundChoice::default(),
        rate: Rate::Pause,
        overlay: (Overlay::Shown, None),
        fresh: Fresh::Yes,
    };
    let playing = |state: &Loop<'_>| state.sound.as_ref().and_then(SoundEngine::playhead).is_some();
    let wait_until = |state: &Loop<'_>, want: bool| {
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while playing(state) != want && std::time::Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert_eq!(playing(state), want);
    };
    let (events, _) = state.input(Input::Line(open.into_bytes()));
    state.follow(&events);
    wait_until(&state, true);
    let (events, _) = state.input(Input::Line(br#"{"cmd":"rate","value":4}"#.to_vec()));
    state.follow(&events);
    wait_until(&state, false);
    let (events, _) = state.input(Input::Line(br#"{"cmd":"rate","value":1}"#.to_vec()));
    state.follow(&events);
    wait_until(&state, true);
    let told: Vec<String> = screen.0.lock().expect("lock").iter().filter(|n| n.starts_with("rate ")).cloned().collect();
    assert_eq!(told, ["rate Forward1", "rate Forward4", "rate Forward1"]);
}

#[test]
fn a_playing_clip_pauses_when_the_window_is_not_seen_and_a_resting_one_says_nothing() {
    let manifest = magplay_core::fixture::Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g1.mp4"));
    let open = format!(r#"{{"cmd":"open","path":{},"frame":3}}"#, serde_json::to_string(&path).expect("path"));
    let screen = Noted::default();
    let mut state = Loop {
        player: Player::new(Box::new(magplay_core::clock::ManualClock::new())),
        feed: None,
        screen: &screen,
        muted: Muted::Off,
        sound: None,
        choice: SoundChoice::default(),
        rate: Rate::Pause,
        overlay: (Overlay::Shown, None),
        fresh: Fresh::Yes,
    };
    assert_eq!(state.input(Input::Unseen), (vec![], None), "no clip");
    state.input(Input::Line(open.into_bytes()));
    assert_eq!(state.input(Input::Unseen), (vec![], None), "paused");
    state.input(Input::Line(br#"{"cmd":"play"}"#.to_vec()));
    let (events, ended) = state.input(Input::Unseen);
    assert_eq!(ended, None);
    assert!(matches!(events[..], [Event::State { state: PlayState::Paused }, Event::Position(_)]), "{events:?}");
}
