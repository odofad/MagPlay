//! The program's loop: lines from the host, and keys from MagPlay's own window, become
//! commands for the player; the player's events go back as lines, and the frame due goes to
//! the screen; until `quit` or until the host closes standard input.
//!
//! Order (PLAN §4): the events a command causes come first, then its `ok`; a failed command
//! gives only its `error`. A key's command goes the same way, with no `id` (coding rulebook
//! §13). The player is ticked after every input and every [`TICK`], so the frame due and
//! `position` keep up with the clock.

use crate::protocol::{self, Input, Writer};
use magplay_core::clock::{Clock, MonotonicClock};
use magplay_core::command::event::{Backend, Drawing, Event, Hello};
use magplay_core::command::{Command, Request, Window};
use magplay_core::error::{Error, ErrorCode};
use magplay_core::media::decode::VideoFrame;
use magplay_core::media::Colour;
use magplay_core::player::feed::FrameFeed;
use magplay_core::player::Player;
use magplay_core::sound::Muted;
use magplay_view::window::FullScreen;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// How often the player is ticked when nothing comes: well under a frame at 60 fps.
const TICK: Duration = Duration::from_millis(4);

/// Where the frames go: the window, or nowhere when headless.
pub trait Screen {
    /// Shows a frame.
    fn show(&self, frame: VideoFrame, colour: Colour);
    /// Shows nothing.
    fn clear(&self);
    /// Fills the screen, or stops filling it.
    fn set_fullscreen(&self, full: FullScreen);
    /// Tells the window whether sound is muted, for its keys.
    fn set_muted(&self, muted: Muted);
}

/// No window: frames are dropped (the test switch, PLAN §5).
#[derive(Debug, Default)]
pub struct NoScreen;

impl Screen for NoScreen {
    fn show(&self, _frame: VideoFrame, _colour: Colour) {}
    fn clear(&self) {}
    fn set_fullscreen(&self, _full: FullScreen) {}
    fn set_muted(&self, _muted: Muted) {}
}

impl Screen for magplay_view::window::Handle {
    fn show(&self, frame: VideoFrame, colour: Colour) {
        magplay_view::window::Handle::show(self, frame, colour);
    }
    fn clear(&self) {
        magplay_view::window::Handle::clear(self);
    }
    fn set_fullscreen(&self, full: FullScreen) {
        magplay_view::window::Handle::set_fullscreen(self, full);
    }
    fn set_muted(&self, muted: Muted) {
        magplay_view::window::Handle::set_muted(self, muted);
    }
}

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

/// Sends `hello`, then runs the loop on `inputs`, writing to `out` and showing frames on
/// `screen`, until `quit` or the host goes.
pub fn run(inputs: &Receiver<Input>, out: &mut Writer, hello: Hello, screen: &dyn Screen) -> Ended {
    run_on(inputs, out, hello, screen, Box::new(MonotonicClock::new()))
}

/// [`run`] on a given clock.
fn run_on(
    inputs: &Receiver<Input>,
    out: &mut Writer,
    hello: Hello,
    screen: &dyn Screen,
    clock: Box<dyn Clock>,
) -> Ended {
    if out.send(&Event::Hello(hello)).is_err() {
        return Ended::HostGone;
    }
    let mut state = Loop { player: Player::new(clock), feed: None, screen, muted: Muted::Off };
    loop {
        let (mut events, ended) = match inputs.recv_timeout(TICK) {
            Ok(input) => state.input(input),
            Err(RecvTimeoutError::Timeout) => (Vec::new(), None),
            Err(RecvTimeoutError::Disconnected) => (Vec::new(), Some(Ended::HostGone)),
        };
        if ended.is_none() {
            events.extend(state.player.tick());
        }
        state.follow(&events);
        events.extend(state.failures());
        // Best effort after quit: the host asked to stop, so a lost reply changes nothing.
        let sent = send_all(out, &events);
        match (ended, sent) {
            (Some(ended), _) => return ended,
            (None, Err(_)) => return Ended::HostGone,
            (None, Ok(())) => {}
        }
    }
}

/// The player, the frames of its clip, and where they go.
struct Loop<'a> {
    player: Player,
    feed: Option<(FrameFeed, Colour)>,
    screen: &'a dyn Screen,
    /// What the window was last told.
    muted: Muted,
}

impl Loop<'_> {
    /// The events for one input, and whether the loop ends after sending them.
    fn input(&mut self, input: Input) -> (Vec<Event>, Option<Ended>) {
        match input {
            Input::Line(line) => match protocol::parse(&line) {
                Ok(request) => {
                    let quit = request.command == Command::Quit;
                    (self.answer(&request), quit.then_some(Ended::Quit))
                }
                Err((id, error)) => {
                    magplay_core::log_debug!("refused a line: {}", error.message());
                    (vec![Event::error(id, &error)], None)
                }
            },
            Input::TooLong => {
                let why = format!("a line was longer than {} bytes", protocol::MAX_LINE);
                (vec![Event::error(None, &Error::new(ErrorCode::BadCommand, why))], None)
            }
            Input::Own(command) => (self.answer(&Request { id: None, command }), None),
            Input::Closed => (Vec::new(), Some(Ended::HostGone)),
        }
    }

    /// The events of one command, then its `ok`; or its `error` alone.
    fn answer(&mut self, request: &Request) -> Vec<Event> {
        let applied = match &request.command {
            Command::Window(window) => self.window(window),
            command => self.player.apply(command),
        };
        match applied {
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

    /// `window`: the screen's, not the player's.
    fn window(&self, window: &Window) -> Result<Vec<Event>, Error> {
        if window.size.is_some() {
            return Err(Error::new(
                ErrorCode::BadCommand,
                "window size is not built yet (build plan M4.3)".to_string(),
            ));
        }
        if let Some(on) = window.fullscreen {
            self.screen.set_fullscreen(if on { FullScreen::On } else { FullScreen::Off });
        }
        Ok(Vec::new())
    }

    /// Follows the player: a new clip gets a feed, a closed one clears the screen, the
    /// frame due goes to the screen once, and the window hears of a change of mute.
    fn follow(&mut self, events: &[Event]) {
        let muted = Muted::from(self.player.sound());
        if self.muted != muted {
            self.muted = muted;
            self.screen.set_muted(muted);
        }
        for event in events {
            match event {
                Event::Opened(_) => {
                    self.feed =
                        self.player.path().zip(self.player.media()).map(|(path, info)| {
                            (FrameFeed::decoding(path.to_path_buf(), info.clone()), info.video.colour)
                        });
                }
                Event::Closed => {
                    self.feed = None;
                    self.screen.clear();
                }
                _ => {}
            }
        }
        if let (Some((feed, colour)), Some(due)) = (self.feed.as_mut(), self.player.frame()) {
            if let Some(frame) = feed.take_due(due) {
                self.screen.show(frame, *colour);
            }
        }
    }

    /// `decode_failed` for the host, once per failure, with the clip and where playback was.
    fn failures(&mut self) -> Option<Event> {
        let error = self.feed.as_mut()?.0.take_failure()?;
        let path = self.player.path()?.to_string_lossy().into_owned();
        Some(Event::error_during_playback(&error, &path, self.player.frame()?))
    }
}

fn send_all(out: &mut Writer, events: &[Event]) -> std::io::Result<()> {
    events.iter().try_for_each(|e| out.send(e))
}

#[cfg(test)]
mod tests;
