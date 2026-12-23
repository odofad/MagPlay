//! The protocol `magplay/1` as Rust types (PLAN §4): commands here, events in [`event`],
//! key names in [`key`].
//!
//! This module owns the protocol's words (coding rulebook §14 and the Owners table): each
//! is spelled once, through a `serde` rename on its type, and nowhere else. A host's line is
//! one JSON object; a command is named by its `cmd` field, an event by its `event` field.
//! Unknown fields are ignored. Within `magplay/1` the types only grow (rulebook §15).
//!
//! Turning a line of text into a [`Request`] (and a bad line into `bad_command`) is the
//! binary's protocol layer; [`Command::validate`] then checks each value's range.

pub mod event;
pub mod key;

use crate::error::{Error, ErrorCode};
use crate::time::FrameNumber;
use key::Key;
use serde::{Deserialize, Serialize};
use std::fmt;

/// The protocol's name and version, sent in `hello`.
pub const PROTOCOL: &str = "magplay/1";

/// The `id` a host gives a command, given back in its reply: a number or a string.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Id {
    /// A whole number.
    Number(i64),
    /// Any text.
    Text(String),
}

/// One line from the host: a command, and the `id` its reply carries if the host gave one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// Echoed in the `ok` or `error` that answers this command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    /// What the host asks for.
    #[serde(flatten)]
    pub command: Command,
}

/// Every command's name, as the host writes it in `cmd`: a line with one of these and a
/// field that will not do is `bad_value`, not `bad_command`.
pub const COMMAND_NAMES: [&str; 14] = [
    "open", "play", "pause", "toggle", "seek", "step", "rate", "loop", "audio", "overlay", "keys", "window", "close",
    "quit",
];

/// A command from the host (PLAN §4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    /// Opens a clip, replacing the current one.
    Open(Open),
    /// Plays at 1×.
    Play,
    /// Pauses.
    Pause,
    /// Plays if paused, pauses if playing.
    Toggle,
    /// Goes to a frame and shows it, paused or playing as before.
    Seek(Seek),
    /// Steps by a number of frames, pausing first.
    Step {
        /// How many frames: forward if positive, back if negative.
        frames: i64,
    },
    /// Sets the shuttle speed.
    Rate {
        /// The speed; 0 pauses.
        value: Rate,
    },
    /// Turns looping on or off.
    Loop {
        /// Whether the clip loops.
        on: bool,
    },
    /// Sound choices; a field left out is left as it is.
    Audio(Audio),
    /// Shows or hides the overlay.
    Overlay {
        /// Whether the overlay shows.
        on: bool,
        /// A new title for it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    /// The keys MagPlay handles itself; every other key goes to the host.
    Keys {
        /// Keys MagPlay keeps.
        own: Vec<Key>,
    },
    /// Window choices; a field left out is left as it is.
    Window(Window),
    /// Closes the clip and keeps the window.
    Close,
    /// Exits.
    Quit,
}

impl Command {
    /// Checks the values a command's types cannot: ranges, and a seek's one target.
    ///
    /// # Errors
    ///
    /// `bad_value`, saying which value, when one is out of its range.
    pub fn validate(&self) -> Result<(), Error> {
        match self {
            Self::Seek(seek) => seek.target().map(|_| ()),
            Self::Audio(audio) => audio.validate(),
            _ => Ok(()),
        }
    }
}

/// The fields of `open`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Open {
    /// The file to play, as the host's path.
    pub path: String,
    /// The title the overlay shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Frame 0's timecode when the file has none, `HH:MM:SS:FF` (`;` for drop-frame).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_tc: Option<String>,
    /// The frame to start on; frame 0 if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<FrameNumber>,
    /// Whether to start playing; paused if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play: Option<bool>,
}

/// The fields of `seek`: exactly one of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Seek {
    /// A frame number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<FrameNumber>,
    /// Seconds from frame 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    /// A timecode, `HH:MM:SS:FF`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tc: Option<String>,
}

/// Where a seek goes: the one target a `seek` names.
#[derive(Debug, Clone, PartialEq)]
pub enum SeekTo {
    /// A frame number.
    Frame(FrameNumber),
    /// Seconds from frame 0.
    Seconds(f64),
    /// A timecode, as the host wrote it.
    Timecode(String),
}

impl Seek {
    /// The one target this seek names.
    ///
    /// # Errors
    ///
    /// `bad_value` if it names none or more than one.
    pub fn target(&self) -> Result<SeekTo, Error> {
        match (self.frame, self.seconds, &self.tc) {
            (Some(f), None, None) => Ok(SeekTo::Frame(f)),
            (None, Some(s), None) => Ok(SeekTo::Seconds(s)),
            (None, None, Some(tc)) => Ok(SeekTo::Timecode(tc.clone())),
            _ => Err(Error::new(ErrorCode::BadValue, "seek needs exactly one of frame, seconds or tc")),
        }
    }
}

/// A shuttle speed: the protocol's integers −2, −1, 0, 1, 2, 4 and 8, and no others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "i8", try_from = "i64")]
pub enum Rate {
    /// Reverse at 2×.
    Back2,
    /// Reverse at 1×.
    Back1,
    /// Paused.
    Pause,
    /// Forward at 1×.
    Forward1,
    /// Forward at 2×.
    Forward2,
    /// Forward at 4×.
    Forward4,
    /// Forward at 8×.
    Forward8,
}

impl From<Rate> for i8 {
    fn from(rate: Rate) -> Self {
        match rate {
            Rate::Back2 => -2,
            Rate::Back1 => -1,
            Rate::Pause => 0,
            Rate::Forward1 => 1,
            Rate::Forward2 => 2,
            Rate::Forward4 => 4,
            Rate::Forward8 => 8,
        }
    }
}

impl TryFrom<i64> for Rate {
    type Error = Error;

    fn try_from(value: i64) -> Result<Self, Error> {
        match value {
            -2 => Ok(Self::Back2),
            -1 => Ok(Self::Back1),
            0 => Ok(Self::Pause),
            1 => Ok(Self::Forward1),
            2 => Ok(Self::Forward2),
            4 => Ok(Self::Forward4),
            8 => Ok(Self::Forward8),
            _ => Err(Error::new(ErrorCode::BadValue, format!("no speed {value}: -2, -1, 0, 1, 2, 4 or 8"))),
        }
    }
}

impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", i8::from(*self))
    }
}

/// A channel's place in one list of every channel of every audio stream, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FlatChannel(pub u32);

/// How the chosen channels reach the speakers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelMap {
    /// Every chosen channel to both sides, at equal level.
    Mix,
    /// The first chosen channel left, the second right.
    Lr,
}

/// The loudest volume a host may ask for: twice the recorded level.
pub const MAX_VOLUME: f64 = 2.0;

/// The fields of `audio`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Audio {
    /// The channels heard, by flat number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<Vec<FlatChannel>>,
    /// How they reach the speakers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<ChannelMap>,
    /// From 0 (silent) to [`MAX_VOLUME`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    /// Whether sound is muted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mute: Option<bool>,
}

impl Audio {
    fn validate(&self) -> Result<(), Error> {
        match self.volume {
            Some(v) if !(0.0..=MAX_VOLUME).contains(&v) => {
                Err(Error::new(ErrorCode::BadValue, format!("volume {v} is outside 0 to {MAX_VOLUME}")))
            }
            _ => Ok(()),
        }
    }
}

/// A window's size in logical pixels; `WxH` in the protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct WindowSize {
    /// Width, at least 1.
    pub width: u32,
    /// Height, at least 1.
    pub height: u32,
}

impl From<WindowSize> for String {
    fn from(size: WindowSize) -> Self {
        format!("{}x{}", size.width, size.height)
    }
}

impl TryFrom<String> for WindowSize {
    type Error = Error;

    fn try_from(text: String) -> Result<Self, Error> {
        let bad = || Error::new(ErrorCode::BadValue, format!("not a window size WxH: {text:?}"));
        let (w, h) = text.split_once('x').ok_or_else(bad)?;
        let width: u32 = w.parse().map_err(|_| bad())?;
        let height: u32 = h.parse().map_err(|_| bad())?;
        if width == 0 || height == 0 {
            return Err(bad());
        }
        Ok(Self { width, height })
    }
}

/// The fields of `window`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Window {
    /// Whether the window fills the screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fullscreen: Option<bool>,
    /// The window's size; its place is the desktop's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<WindowSize>,
}

#[cfg(test)]
mod tests;
