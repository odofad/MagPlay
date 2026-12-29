//! The protocol on standard input and output (PLAN §4; rulebook §15).
//!
//! The only place that writes to standard output: one JSON object a line, flushed after
//! every line, so a host never waits on a buffer. Lines from the host are untrusted
//! (rulebook §20): a line that is too long, not UTF-8, not JSON or not a known command gives
//! a `bad_command` error, with the line's `id` when one can be read, and reading goes on.

use magplay_core::command::event::Event;
use magplay_core::command::key::{Key, Modifier};
use magplay_core::command::{Command, Id, Request, COMMAND_NAMES};
use magplay_core::error::{Error, ErrorCode};
use serde::Deserialize;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc::{self, Receiver, Sender};

/// The longest line a host may send, in bytes; longer is `bad_command`.
pub const MAX_LINE: usize = 64 * 1024;

/// What the reader thread passes on.
#[derive(Debug)]
pub enum Input {
    /// One line, without its newline.
    Line(Vec<u8>),
    /// A line longer than [`MAX_LINE`], which was skipped to its end.
    TooLong,
    /// Standard input closed: the host has gone.
    Closed,
    /// A command from a key in MagPlay's own window (the key map in `magplay-view`).
    Own(Command),
    /// A key pressed in the window that is the host's: sent on as a `key` event.
    Key {
        /// The key, by the protocol's name.
        key: Key,
        /// The modifiers held.
        mods: Vec<Modifier>,
    },
    /// Nobody can see the window: a playing clip pauses.
    Unseen,
}

/// Reads lines from `reader` on a thread named `host-lines`, sending each to the receiver.
/// The thread ends when the input closes or the receiver is dropped. The sender is given
/// too, for the window's keys.
///
/// # Errors
///
/// When the thread cannot be started.
pub fn spawn_reader(reader: impl Read + Send + 'static) -> std::io::Result<(Sender<Input>, Receiver<Input>)> {
    let (sender, receiver) = mpsc::channel();
    let own = sender.clone();
    std::thread::Builder::new().name("host-lines".into()).spawn(move || {
        let mut reader = BufReader::new(reader);
        loop {
            // A read that fails is not the host closing its side: it is said, then MagPlay
            // ends as if it had, because nothing more can be read.
            let input = read_line(&mut reader).unwrap_or_else(|e| {
                magplay_core::log_error!("reading standard input failed: {e}");
                Input::Closed
            });
            let closed = matches!(input, Input::Closed);
            if sender.send(input).is_err() || closed {
                return;
            }
        }
    })?;
    Ok((own, receiver))
}

/// One line, at most [`MAX_LINE`] bytes; a longer one is read to its end and dropped.
/// `Closed` only at the end of the input; a read that fails is an error.
fn read_line(reader: &mut impl BufRead) -> std::io::Result<Input> {
    let mut line = Vec::new();
    let limit = u64::try_from(MAX_LINE).unwrap_or(u64::MAX) + 1;
    if Read::take(&mut *reader, limit).read_until(b'\n', &mut line)? == 0 {
        return Ok(Input::Closed);
    }
    if line.last() == Some(&b'\n') {
        line.pop();
        return Ok(Input::Line(line));
    }
    if line.len() <= MAX_LINE {
        return Ok(Input::Line(line));
    }
    // The rest of the long line is read and dropped, up to its newline.
    reader.read_until(b'\n', &mut Vec::new())?;
    Ok(Input::TooLong)
}

/// A line's `id` and `cmd` alone, for answering a line that is not a command.
#[derive(Deserialize)]
struct Heading {
    id: Option<Id>,
    cmd: Option<String>,
}

/// The request in a line, or the `bad_command` error for it, with the line's `id` if found.
///
/// # Errors
///
/// `bad_command`, and the `id` to answer with, for a line that is not a command.
pub fn parse(line: &[u8]) -> Result<Request, (Option<Id>, Error)> {
    let bad = |id, why: String| (id, Error::new(ErrorCode::BadCommand, why));
    let text = std::str::from_utf8(line).map_err(|_| bad(None, "the line is not UTF-8".into()))?;
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| bad(None, format!("the line is not JSON: {e}")))?;
    let heading = Heading::deserialize(&value).ok();
    let id = heading.as_ref().and_then(|h| h.id.clone());
    let known = heading.as_ref().and_then(|h| h.cmd.as_deref()).is_some_and(|c| COMMAND_NAMES.contains(&c));
    Request::deserialize(&value).map_err(|e| {
        // A known command with a field that will not do is a bad value, not a bad command.
        if known {
            (id, Error::new(ErrorCode::BadValue, format!("{e}")))
        } else {
            bad(id, format!("not a command: {e}"))
        }
    })
}

/// Writes events to standard output (or another writer, in tests), a line each, flushed.
pub struct Writer {
    out: Box<dyn Write + Send>,
}

impl Writer {
    /// A writer to standard output.
    #[must_use]
    pub fn new() -> Self {
        Self { out: Box::new(std::io::stdout()) }
    }

    /// A writer to `out`, for tests.
    #[cfg(test)]
    #[must_use]
    pub fn to(out: Box<dyn Write + Send>) -> Self {
        Self { out }
    }

    /// Writes one event as one line and flushes it.
    ///
    /// # Errors
    ///
    /// When standard output cannot be written: the host has gone.
    pub fn send(&mut self, event: &Event) -> std::io::Result<()> {
        let mut line = serde_json::to_vec(event).map_err(std::io::Error::other)?;
        line.push(b'\n');
        self.out.write_all(&line)?;
        self.out.flush()
    }
}

#[cfg(test)]
mod tests;
