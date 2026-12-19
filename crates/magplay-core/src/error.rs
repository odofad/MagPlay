//! MagPlay's one error type: a stable [`ErrorCode`] and a message for people.
//!
//! The codes are the protocol's (PLAN §4) and nothing else (coding rulebook §4). Hosts
//! and tests match on the code, never on the message. An internal failure with no code
//! of its own is given the nearest one where it is made.

use serde::{Deserialize, Serialize};
use std::fmt;

/// The protocol's stable error codes. Within `magplay/1` codes are only added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The file does not exist.
    NotFound,
    /// The file exists but cannot be read or opened as media.
    Unreadable,
    /// The file has no video stream.
    NoVideo,
    /// Decoding failed beyond skipping a broken frame.
    DecodeFailed,
    /// A line that is not a command: too long, not UTF-8, not JSON, or an unknown command.
    BadCommand,
    /// A known command with a value out of its range or of the wrong kind.
    BadValue,
    /// No sound device: MagPlay plays silent.
    NoDevice,
    /// No usable graphics backend: MagPlay exits.
    NoGpu,
    /// No Wayland session to open a window in: MagPlay exits.
    NoDisplay,
}

/// An error: its code, and a message for the log and for people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    code: ErrorCode,
    message: String,
}

impl Error {
    /// An error with `code` and a message saying what went wrong, with its context.
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }

    /// The stable code: what callers match on.
    #[must_use]
    pub fn code(&self) -> ErrorCode {
        self.code
    }

    /// The message, for the log and for people; never matched on.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_written_as_the_protocol_spells_them() {
        let all = [
            (ErrorCode::NotFound, "not_found"),
            (ErrorCode::Unreadable, "unreadable"),
            (ErrorCode::NoVideo, "no_video"),
            (ErrorCode::DecodeFailed, "decode_failed"),
            (ErrorCode::BadCommand, "bad_command"),
            (ErrorCode::BadValue, "bad_value"),
            (ErrorCode::NoDevice, "no_device"),
            (ErrorCode::NoGpu, "no_gpu"),
            (ErrorCode::NoDisplay, "no_display"),
        ];
        for (code, word) in all {
            let json = serde_json::to_string(&code).expect("serialises");
            assert_eq!(json, format!("\"{word}\""));
            assert_eq!(serde_json::from_str::<ErrorCode>(&json).expect("parses"), code);
        }
    }

    #[test]
    fn an_error_keeps_its_code_and_message() {
        let e = Error::new(ErrorCode::NotFound, "no file /m/A001.mp4");
        assert_eq!(e.code(), ErrorCode::NotFound);
        assert_eq!(e.to_string(), e.message());
    }
}
