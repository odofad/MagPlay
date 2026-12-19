//! The program's loop: lines from the host become commands for the player, and the
//! player's events go back as lines, until `quit` or until the host closes standard input.
//!
//! Order (PLAN §4): the events a command causes come first, then its `ok`; a failed command
//! gives only its `error`. The player is ticked between lines and every [`TICK`], so the
//! frame due and `position` keep up with the clock.

use crate::protocol::{self, Input, Writer};
use magplay_core::clock::MonotonicClock;
use magplay_core::command::event::{Backend, Drawing, Event, Hello};
use magplay_core::command::{Command, Request};
use magplay_core::player::Player;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// How often the player is ticked when no line comes: well under a frame at 60 fps.
const TICK: Duration = Duration::from_millis(4);

/// Why the loop ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The host sent `quit`.
    Quit,
    /// The host closed standard input, or stopped reading standard output.
    HostGone,
}

impl Ended {
    /// Why, for the log.
    #[must_use]
    pub fn why(self) -> &'static str {
        match self {
            Self::Quit => "the host sent quit",
            Self::HostGone => "the host closed its side",
        }
    }
}

/// The `hello` for a backend and a way of drawing.
#[must_use]
pub fn hello(backend: Backend, drawing: Drawing) -> Hello {
    Hello::new(env!("CARGO_PKG_VERSION"), backend, drawing)
}

/// Sends `hello`, then runs the loop on `lines`, writing to `out`, until `quit` or the host goes.
pub fn run(lines: &Receiver<Input>, out: &mut Writer, hello: Hello) -> Ended {
    if out.send(&Event::Hello(hello)).is_err() {
        return Ended::HostGone;
    }
    let mut player = Player::new(Box::new(MonotonicClock::new()));
    loop {
        let events = match lines.recv_timeout(TICK) {
            Ok(Input::Line(line)) => match protocol::parse(&line) {
                Ok(request) => {
                    let quit = request.command == Command::Quit;
                    let events = answer(&mut player, &request);
                    if quit {
                        // Best effort: the host asked to stop, so a lost reply changes nothing.
                        let _ = send_all(out, &events);
                        return Ended::Quit;
                    }
                    events
                }
                Err((id, error)) => {
                    magplay_core::log_debug!("refused a line: {}", error.message());
                    vec![Event::error(id, &error)]
                }
            },
            Ok(Input::TooLong) => {
                let error = magplay_core::error::Error::new(
                    magplay_core::error::ErrorCode::BadCommand,
                    format!("a line was longer than {} bytes", protocol::MAX_LINE),
                );
                vec![Event::error(None, &error)]
            }
            Ok(Input::Closed) | Err(RecvTimeoutError::Disconnected) => return Ended::HostGone,
            Err(RecvTimeoutError::Timeout) => player.tick(),
        };
        if send_all(out, &events).is_err() {
            return Ended::HostGone;
        }
    }
}

/// The events of one command, then its `ok`; or its `error` alone.
fn answer(player: &mut Player, request: &Request) -> Vec<Event> {
    match player.apply(&request.command) {
        Ok(mut events) => {
            events.extend(request.id.clone().map(|id| Event::Ok { id }));
            events
        }
        Err(error) => {
            magplay_core::log_warn!("a command failed: {}", error.message());
            vec![Event::error(request.id.clone(), &error)]
        }
    }
}

fn send_all(out: &mut Writer, events: &[Event]) -> std::io::Result<()> {
    events.iter().try_for_each(|e| out.send(e))
}

#[cfg(test)]
mod tests;
