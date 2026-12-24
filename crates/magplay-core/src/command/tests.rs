//! Tests of the protocol's commands: every command of PLAN §4 as the exact JSON a host
//! sends, and back. The events' tests are in `event.rs`.

use super::key::{Key, NamedKey};
use super::*;

fn request(line: &str) -> Request {
    serde_json::from_str(line).unwrap_or_else(|e| panic!("{line}: {e}"))
}

/// `line` reads as `command` with `id`, and `command` writes back as `line` exactly.
fn same_command(line: &str, id: Option<Id>, command: Command) {
    let want = Request { id, command };
    assert_eq!(request(line), want, "{line}");
    assert_eq!(serde_json::to_string(&want).expect("serialises"), line);
}

#[test]
fn every_command_reads_and_writes_as_plan_4_spells_it() {
    let open = Open {
        path: "/cache/A001.mp4".into(),
        title: Some("A001 – Ñandú".into()),
        start_tc: Some("10:04:12;05".into()),
        frame: Some(FrameNumber(250)),
        play: Some(true),
    };
    same_command(
        r#"{"id":1,"cmd":"open","path":"/cache/A001.mp4","title":"A001 – Ñandú","start_tc":"10:04:12;05","frame":250,"play":true}"#,
        Some(Id::Number(1)),
        Command::Open(open),
    );
    same_command(r#"{"cmd":"play"}"#, None, Command::Play);
    same_command(r#"{"cmd":"pause"}"#, None, Command::Pause);
    same_command(r#"{"id":"t","cmd":"toggle"}"#, Some(Id::Text("t".into())), Command::Toggle);
    same_command(r#"{"cmd":"step","frames":-3}"#, None, Command::Step { frames: -3 });
    same_command(r#"{"cmd":"rate","value":-2}"#, None, Command::Rate { value: Rate::Back2 });
    same_command(r#"{"cmd":"loop","on":true}"#, None, Command::Loop { on: true });
    same_command(r#"{"cmd":"overlay","on":false}"#, None, Command::Overlay { on: false, title: None });
    same_command(r#"{"cmd":"close"}"#, None, Command::Close);
    same_command(r#"{"cmd":"quit"}"#, None, Command::Quit);
}

#[test]
fn seek_audio_keys_and_window_read_and_write_as_plan_4_spells_them() {
    let seek = |frame, seconds, tc| Command::Seek(Seek { frame, seconds, tc });
    same_command(r#"{"cmd":"seek","frame":42}"#, None, seek(Some(FrameNumber(42)), None, None));
    same_command(r#"{"cmd":"seek","seconds":1.5}"#, None, seek(None, Some(1.5), None));
    same_command(r#"{"cmd":"seek","tc":"01:00:00:00"}"#, None, seek(None, None, Some("01:00:00:00".into())));
    let audio = Audio {
        channels: Some(vec![FlatChannel(0), FlatChannel(3)]),
        map: Some(ChannelMap::Lr),
        volume: Some(0.5),
        mute: Some(false),
    };
    same_command(
        r#"{"cmd":"audio","channels":[0,3],"map":"lr","volume":0.5,"mute":false}"#,
        None,
        Command::Audio(audio),
    );
    let only_map = Audio { channels: None, map: Some(ChannelMap::Mix), volume: None, mute: None };
    same_command(r#"{"cmd":"audio","map":"mix"}"#, None, Command::Audio(only_map));
    let own = vec![Key::Named(NamedKey::Space), Key::Char('j'), Key::Char('M'), Key::Named(NamedKey::Esc)];
    same_command(r#"{"cmd":"keys","own":["Space","j","M","Esc"]}"#, None, Command::Keys { own });
    let window = Window { fullscreen: Some(true), size: Some(WindowSize { width: 960, height: 540 }) };
    same_command(r#"{"cmd":"window","fullscreen":true,"size":"960x540"}"#, None, Command::Window(window));
}

/// The rule of `docs/protocol.md` section 7: a field MagPlay does not know, in a command it
/// does, is passed over, whatever its name, type or depth, so an older MagPlay plays on
/// under a newer host. It neither rescues a missing field nor excuses a wrong one.
#[test]
fn unknown_fields_are_ignored() {
    let r = request(r#"{"cmd":"step","frames":1,"later":"a field from magplay/1.1","n":[1,2]}"#);
    assert_eq!(r.command, Command::Step { frames: 1 });
    let r = request(r#"{"cmd":"quit","id":3,"why":"done"}"#);
    assert_eq!((r.id, r.command), (Some(Id::Number(3)), Command::Quit));
    // Any type, nested as deep as it likes, a known name in the wrong case, a known
    // field of another command.
    let r = request(r#"{"cmd":"play","id":4,"a":null,"b":{"cmd":"quit","frames":{"x":[[]]}},"Frames":2,"path":"x"}"#);
    assert_eq!((r.id, r.command), (Some(Id::Number(4)), Command::Play));
    // Inside a nested object too: `audio` keeps its known fields.
    let r = request(r#"{"cmd":"audio","volume":0.5,"fade":"in","id":5}"#);
    assert_eq!(r.command, Command::Audio(Audio { channels: None, map: None, volume: Some(0.5), mute: None }));
    // A command made only of unknown fields is that command with nothing asked.
    let nothing = Audio { channels: None, map: None, volume: None, mute: None };
    assert_eq!(request(r#"{"cmd":"audio","fade":"in"}"#).command, Command::Audio(nothing));
    // Unknown fields rescue nothing: a missing or wrong known field still fails.
    assert!(serde_json::from_str::<Request>(r#"{"cmd":"step","frame":1,"later":true}"#).is_err());
    assert!(serde_json::from_str::<Request>(r#"{"cmd":"step","frames":"one","later":true}"#).is_err());
}

#[test]
fn unknown_commands_and_wrong_shapes_do_not_parse() {
    for line in [
        r#"{"cmd":"rewind"}"#,
        r#"{"cmd":"Play"}"#,
        r#"{"frames":1}"#,
        r#"{"cmd":"step"}"#,
        r#"{"cmd":"step","frames":"one"}"#,
        r#"{"cmd":"audio","map":"left"}"#,
        r#"{"cmd":"keys","own":["Shift"]}"#,
        r#"[]"#,
    ] {
        assert!(serde_json::from_str::<Request>(line).is_err(), "{line}");
    }
}

#[test]
fn only_the_protocols_speeds_are_speeds() {
    for (n, rate) in [(-2, Rate::Back2), (-1, Rate::Back1), (0, Rate::Pause), (1, Rate::Forward1), (8, Rate::Forward8)]
    {
        assert_eq!(Rate::try_from(n).expect("a speed"), rate);
        assert_eq!(rate.to_string(), n.to_string());
    }
    for n in [-8, -4, -3, 3, 5, 16] {
        assert_eq!(Rate::try_from(n).expect_err("not a speed").code(), ErrorCode::BadValue, "{n}");
    }
    assert!(serde_json::from_str::<Request>(r#"{"cmd":"rate","value":3}"#).is_err());
    assert!(serde_json::from_str::<Request>(r#"{"cmd":"rate","value":1.5}"#).is_err());
}

#[test]
fn a_seek_names_exactly_one_target() {
    let seek = |line| match request(line).command {
        Command::Seek(seek) => seek,
        other => panic!("not a seek: {other:?}"),
    };
    assert_eq!(seek(r#"{"cmd":"seek","frame":9}"#).target().expect("one"), SeekTo::Frame(FrameNumber(9)));
    for line in
        [r#"{"cmd":"seek"}"#, r#"{"cmd":"seek","frame":9,"seconds":1.0}"#, r#"{"cmd":"seek","frame":1,"tc":"x"}"#]
    {
        let command = request(line).command;
        assert_eq!(command.validate().expect_err(line).code(), ErrorCode::BadValue, "{line}");
    }
}

#[test]
fn volume_stays_between_0_and_2() {
    let audio = |v| Command::Audio(Audio { channels: None, map: None, volume: Some(v), mute: None });
    for ok in [0.0, 1.0, MAX_VOLUME] {
        assert_eq!(audio(ok).validate(), Ok(()), "{ok}");
    }
    for bad in [-0.1, 2.01, f64::NAN, f64::INFINITY] {
        assert_eq!(audio(bad).validate().expect_err("out of range").code(), ErrorCode::BadValue, "{bad}");
    }
}

#[test]
fn window_sizes_are_w_x_h_and_never_zero() {
    let size = |text: &str| WindowSize::try_from(text.to_owned());
    assert_eq!(size("1280x720").expect("a size"), WindowSize { width: 1280, height: 720 });
    for bad in ["1280", "x720", "0x720", "1280x0", "1280X720", "-1x5", "12.5x5", ""] {
        assert_eq!(size(bad).expect_err(bad).code(), ErrorCode::BadValue, "{bad}");
    }
}
