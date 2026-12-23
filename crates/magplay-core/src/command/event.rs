//! The events MagPlay sends the host (PLAN §4), named by their `event` field.
//!
//! A field the protocol says may be null (`timecode`, `tc`, an `error`'s `id`) is written
//! as `null`, never left out, so hosts can rely on every field being there.

use super::key::{Key, Modifier};
use super::{Id, Rate, PROTOCOL};
use crate::error::{Error, ErrorCode};
use crate::time::{FrameNumber, FrameRate};
use serde::{Deserialize, Serialize};

/// An event from MagPlay (PLAN §4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    /// The first line, once.
    Hello(Hello),
    /// A command with an `id` succeeded.
    Ok {
        /// The command's `id`.
        id: Id,
    },
    /// A command failed, or something went wrong with no command to answer.
    Error {
        /// The command's `id`, or null.
        id: Option<Id>,
        /// The stable code hosts match on.
        code: ErrorCode,
        /// For people and the log.
        message: String,
        /// The clip, for a problem during playback (`decode_failed`); absent otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
        /// Where playback was when the problem came; absent when `path` is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame: Option<FrameNumber>,
    },
    /// A clip opened.
    Opened(Opened),
    /// Where playback is.
    Position(Position),
    /// Playing, paused or ended.
    State {
        /// The new state.
        state: PlayState,
    },
    /// A key pressed in the window that MagPlay does not handle.
    Key {
        /// The key, by the protocol's name.
        key: Key,
        /// The modifiers held with it.
        mods: Vec<Modifier>,
    },
    /// The clip was closed.
    Closed,
}

impl Event {
    /// The `error` event for `error`, answering the command with `id` if there is one.
    #[must_use]
    pub fn error(id: Option<Id>, error: &Error) -> Self {
        Self::Error { id, code: error.code(), message: error.message().to_owned(), path: None, frame: None }
    }

    /// The `error` event, with no `id`, for a problem with the clip at `path` while playback
    /// was at `frame`.
    #[must_use]
    pub fn error_during_playback(error: &Error, path: &str, frame: FrameNumber) -> Self {
        Self::Error {
            id: None,
            code: error.code(),
            message: error.message().to_owned(),
            path: Some(path.to_owned()),
            frame: Some(frame),
        }
    }
}

/// How the picture is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backend {
    /// Vulkan.
    Vulkan,
    /// OpenGL (or GL ES), the fallback.
    Gl,
}

/// The fields of `hello`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    /// Always [`PROTOCOL`].
    pub protocol: String,
    /// MagPlay's version.
    pub version: String,
    /// How the picture is drawn.
    pub backend: Backend,
    /// True when the CPU draws the picture rather than a GPU.
    pub software: bool,
}

impl Hello {
    /// `hello` for this protocol, from MagPlay `version` drawing with `backend`.
    #[must_use]
    pub fn new(version: impl Into<String>, backend: Backend, drawing: Drawing) -> Self {
        Self { protocol: PROTOCOL.to_owned(), version: version.into(), backend, software: drawing == Drawing::Software }
    }
}

/// Whether a GPU or the CPU draws the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Drawing {
    /// A graphics card.
    Gpu,
    /// The CPU, through a software renderer.
    Software,
}

/// One channel of one audio stream, as `opened` lists them, in flat order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioChannel {
    /// The audio stream's number among the clip's audio streams, from 0.
    pub stream: u32,
    /// The channel's number within its stream, from 0.
    pub channel: u32,
    /// The stream's channel layout as FFmpeg names it (`stereo`, `mono`, `5.1`).
    pub layout_name: String,
}

/// The fields of `opened`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Opened {
    /// The file, as the host gave it.
    pub path: String,
    /// How many frames the clip has.
    pub frames: u64,
    /// The frame rate.
    pub fps: FrameRate,
    /// The length in seconds.
    pub duration_s: f64,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Frame 0's timecode, or null.
    pub timecode: Option<String>,
    /// Every channel of every audio stream, in flat order; at most 16.
    pub audio: Vec<AudioChannel>,
    /// How many channels the clip has in all: more than `audio` lists when over 16.
    #[serde(default)]
    pub channels_total: usize,
}

/// The fields of `position`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Position {
    /// The frame shown.
    pub frame: FrameNumber,
    /// Seconds from frame 0.
    pub seconds: f64,
    /// The frame's timecode, or null.
    pub tc: Option<String>,
    /// The shuttle speed.
    pub rate: Rate,
}

/// Playing, paused or ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayState {
    /// Playing at some speed.
    Playing,
    /// Paused.
    Paused,
    /// Stopped at the last frame (or the first, in reverse), not looping.
    Ended,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::key::NamedKey;

    /// `event` writes as `line` exactly, and reads back as `event`.
    fn same_event(line: &str, event: Event) {
        assert_eq!(serde_json::to_string(&event).expect("serialises"), line);
        assert_eq!(serde_json::from_str::<Event>(line).expect("parses"), event, "{line}");
    }

    #[test]
    fn every_event_writes_and_reads_as_plan_4_spells_it() {
        same_event(
            r#"{"event":"hello","protocol":"magplay/1","version":"0.1.0","backend":"vulkan","software":false}"#,
            Event::Hello(Hello::new("0.1.0", Backend::Vulkan, Drawing::Gpu)),
        );
        same_event(
            r#"{"event":"hello","protocol":"magplay/1","version":"0.1.0","backend":"gl","software":true}"#,
            Event::Hello(Hello::new("0.1.0", Backend::Gl, Drawing::Software)),
        );
        same_event(r#"{"event":"ok","id":7}"#, Event::Ok { id: Id::Number(7) });
        let missing = Error::new(ErrorCode::NotFound, "no file /x.mp4");
        same_event(
            r#"{"event":"error","id":"a","code":"not_found","message":"no file /x.mp4"}"#,
            Event::error(Some(Id::Text("a".into())), &missing),
        );
        let bad = Error::new(ErrorCode::BadCommand, "not JSON");
        same_event(
            r#"{"event":"error","id":null,"code":"bad_command","message":"not JSON"}"#,
            Event::error(None, &bad),
        );
        same_event(r#"{"event":"state","state":"ended"}"#, Event::State { state: PlayState::Ended });
        same_event(r#"{"event":"key","key":"m","mods":[]}"#, Event::Key { key: Key::Char('m'), mods: vec![] });
        same_event(
            r#"{"event":"key","key":"Space","mods":["shift"]}"#,
            Event::Key { key: Key::Named(NamedKey::Space), mods: vec![Modifier::Shift] },
        );
        same_event(r#"{"event":"closed"}"#, Event::Closed);
    }

    #[test]
    fn opened_and_position_carry_every_field_null_included() {
        let opened = Opened {
            path: "/cache/A001.mp4".into(),
            frames: 1798,
            fps: FrameRate::new(30000, 1001).expect("a rate"),
            duration_s: 59.993,
            width: 568,
            height: 320,
            timecode: None,
            audio: vec![
                AudioChannel { stream: 0, channel: 0, layout_name: "stereo".into() },
                AudioChannel { stream: 0, channel: 1, layout_name: "stereo".into() },
                AudioChannel { stream: 1, channel: 0, layout_name: "mono".into() },
            ],
            channels_total: 3,
        };
        same_event(
            concat!(
                r#"{"event":"opened","path":"/cache/A001.mp4","frames":1798,"fps":"30000/1001","duration_s":59.993,"#,
                r#""width":568,"height":320,"timecode":null,"audio":[{"stream":0,"channel":0,"layout_name":"stereo"},"#,
                r#"{"stream":0,"channel":1,"layout_name":"stereo"},{"stream":1,"channel":0,"layout_name":"mono"}],"#,
                r#""channels_total":3}"#
            ),
            Event::Opened(opened),
        );
        let position =
            Position { frame: FrameNumber(30), seconds: 1.001, tc: Some("10:00:01;00".into()), rate: Rate::Forward1 };
        same_event(
            r#"{"event":"position","frame":30,"seconds":1.001,"tc":"10:00:01;00","rate":1}"#,
            Event::Position(position),
        );
    }
}
