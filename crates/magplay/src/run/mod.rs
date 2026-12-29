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
use magplay_core::command::event::{Backend, Drawing, Event, Hello, PlayState};
use magplay_core::command::key::Key;
use magplay_core::command::{Command, Rate, Request, Window, WindowSize};
use magplay_core::error::{Error, ErrorCode};
use magplay_core::media::decode::VideoFrame;
use magplay_core::media::Colour;
use magplay_core::player::feed::{Direction, FrameFeed};
use magplay_core::player::readout::{Overlay, Readout};
use magplay_core::player::Player;
use magplay_core::sound::device::DeviceSink;
use magplay_core::sound::engine::{self, Control, SoundEngine};
use magplay_core::sound::meters::Meters;
use magplay_core::sound::mixer::SoundChoice;
use magplay_core::sound::Muted;
use magplay_view::window::{Fresh, FullScreen};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::Duration;

/// How often the player is ticked when nothing comes, while playing or a frame is awaited:
/// well under a frame at 60 fps.
const TICK: Duration = Duration::from_millis(4);
/// How often when paused with the frame on screen: nothing moves but the host's lines,
/// which wake the loop on their own (waking every 4 ms while paused costs 4 % of a core).
const TICK_AT_REST: Duration = Duration::from_millis(50);

/// Where the frames go: the window, or nowhere when headless.
pub trait Screen {
    /// Shows a frame; `Fresh::Yes` for the first after an `open` or a `seek`.
    fn show(&self, frame: Arc<VideoFrame>, colour: Colour, fresh: Fresh);
    /// Shows nothing.
    fn clear(&self);
    /// Fills the screen, or stops filling it.
    fn set_fullscreen(&self, full: FullScreen);
    /// Tells the window whether sound is muted, for its keys.
    fn set_muted(&self, muted: Muted);
    /// The channel meters to draw, or none.
    fn show_meters(&self, meters: Option<Arc<Meters>>);
    /// One second of the open clip's frames, rounded, for the window's keys; 0 with no clip.
    fn set_frames_in_a_second(&self, frames: u32);
    /// The shuttle rate now, for the window's `j` `k` `l`.
    fn set_rate(&self, rate: Rate);
    /// The keys MagPlay keeps; every other goes to the host (`keys`).
    fn set_own_keys(&self, keys: Vec<Key>);
    /// Asks for a window of `size`.
    fn set_size(&self, size: WindowSize);
    /// Whether the overlay is drawn, and what it reads (`None` with no clip, or hidden).
    fn show_overlay(&self, shown: Overlay, readout: Option<Readout>);
}

/// No window: frames are dropped (the test switch, PLAN §5).
#[derive(Debug, Default)]
pub struct NoScreen;

impl Screen for NoScreen {
    fn show(&self, _frame: Arc<VideoFrame>, _colour: Colour, _fresh: Fresh) {}
    fn clear(&self) {}
    fn set_fullscreen(&self, _full: FullScreen) {}
    fn set_muted(&self, _muted: Muted) {}
    fn show_meters(&self, _meters: Option<Arc<Meters>>) {}
    fn set_frames_in_a_second(&self, _frames: u32) {}
    fn set_rate(&self, _rate: Rate) {}
    fn set_own_keys(&self, _keys: Vec<Key>) {}
    fn set_size(&self, _size: WindowSize) {}
    fn show_overlay(&self, _shown: Overlay, _readout: Option<Readout>) {}
}

impl Screen for magplay_view::window::Handle {
    fn show(&self, frame: Arc<VideoFrame>, colour: Colour, fresh: Fresh) {
        magplay_view::window::Handle::show(self, frame, colour, fresh);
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
    fn show_meters(&self, meters: Option<Arc<Meters>>) {
        magplay_view::window::Handle::show_meters(self, meters);
    }
    fn set_frames_in_a_second(&self, frames: u32) {
        magplay_view::window::Handle::set_frames_in_a_second(self, frames);
    }
    fn set_rate(&self, rate: Rate) {
        magplay_view::window::Handle::set_rate(self, rate);
    }
    fn set_own_keys(&self, keys: Vec<Key>) {
        magplay_view::window::Handle::set_own_keys(self, keys);
    }
    fn set_size(&self, size: WindowSize) {
        magplay_view::window::Handle::set_size(self, size);
    }
    fn show_overlay(&self, shown: Overlay, readout: Option<Readout>) {
        magplay_view::window::Handle::show_overlay(self, shown, readout);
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

/// Where sound goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// The default output device; with none, the host hears `no_device` once and MagPlay
    /// plays silent (PLAN §4).
    Device,
    /// Nowhere: headless, for hosts' tests, where a transcript must not depend on the
    /// machine's sound.
    Silent,
}

/// Sends `hello`, then runs the loop on `inputs`, writing to `out` and showing frames on
/// `screen`, with sound as `sound` says, until `quit` or the host goes.
pub fn run(inputs: &Receiver<Input>, out: &mut Writer, hello: Hello, screen: &dyn Screen, sound: Sound) -> Ended {
    let (engine, no_device) = match sound {
        Sound::Silent => (None, None),
        Sound::Device => match sound_engine() {
            Ok(engine) => (Some(engine), None),
            Err(error) => {
                magplay_core::log_warn!("{}", error.message());
                (None, Some(Event::error(None, &error)))
            }
        },
    };
    run_on(inputs, out, hello, screen, Box::new(MonotonicClock::new()), engine, no_device)
}

/// The sound thread on the default device.
fn sound_engine() -> Result<SoundEngine, Error> {
    let (sink, producer) = DeviceSink::open(SoundEngine::ring_for).map_err(|e| engine::no_device(&e))?;
    SoundEngine::spawn(Box::new(sink), producer)
        .map_err(|e| Error::new(ErrorCode::NoDevice, format!("cannot start the sound thread: {e}; playing silent")))
}

/// [`run`] on a given clock and sound engine (`None`: silent), with an event to send after
/// `hello`.
fn run_on(
    inputs: &Receiver<Input>,
    out: &mut Writer,
    hello: Hello,
    screen: &dyn Screen,
    clock: Box<dyn Clock>,
    sound: Option<SoundEngine>,
    after_hello: Option<Event>,
) -> Ended {
    if out.send(&Event::Hello(hello)).is_err() {
        return Ended::HostGone;
    }
    if let Some(event) = after_hello {
        if out.send(&event).is_err() {
            return Ended::HostGone;
        }
    }
    let mut player = Player::new(clock);
    if let Some(engine) = &sound {
        player.set_sound_clock(Box::new(engine.clock()));
    }
    let mut state = Loop {
        player,
        feed: None,
        screen,
        muted: Muted::Off,
        sound,
        choice: SoundChoice::default(),
        rate: Rate::Pause,
        overlay: (Overlay::Shown, None),
        fresh: Fresh::Yes,
    };
    loop {
        let (mut events, ended) = match inputs.recv_timeout(state.tick_every()) {
            Ok(input) => state.input(input),
            Err(RecvTimeoutError::Timeout) => (Vec::new(), None),
            Err(RecvTimeoutError::Disconnected) => (Vec::new(), Some(Ended::HostGone)),
        };
        if ended.is_none() {
            events.extend(state.player.tick());
            if state.player.take_wrapped() && state.sound_wanted() {
                // The loop went round: sound from frame 0, as after a seek.
                state.sound_from_the_frame_due();
            }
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
    /// The sound thread, or `None` when playing silent.
    sound: Option<SoundEngine>,
    /// What the sound thread was last told is heard.
    choice: SoundChoice,
    /// The rate the window was last told.
    rate: Rate,
    /// The overlay the window was last told.
    overlay: (Overlay, Option<Readout>),
    /// Whether the next frame shown is the first after an `open` or a `seek`.
    fresh: Fresh,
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
            Input::Key { key, mods } => (vec![Event::Key { key, mods }], None),
            // As the `Space` key would: it stays paused when the window is seen again.
            Input::Unseen if self.player.state() == PlayState::Playing => {
                magplay_core::log_info!("paused: the window is hidden");
                (self.answer(&Request { id: None, command: Command::Pause }), None)
            }
            Input::Unseen => (Vec::new(), None),
            Input::Closed => (Vec::new(), Some(Ended::HostGone)),
        }
    }

    /// The events of one command, then its `ok`; or its `error` alone.
    fn answer(&mut self, request: &Request) -> Vec<Event> {
        let applied = match &request.command {
            Command::Window(window) => self.window(window),
            Command::Keys { own } => {
                self.screen.set_own_keys(own.clone());
                Ok(Vec::new())
            }
            command => self.player.apply(command),
        };
        match applied {
            Ok(mut events) => {
                let moved = matches!(
                    request.command,
                    Command::Seek(_) | Command::Play | Command::Toggle | Command::Rate { .. }
                );
                if matches!(request.command, Command::Seek(_) | Command::Open(_)) {
                    // The next frame shown is the first of a new place: said whatever its number.
                    self.fresh = Fresh::Yes;
                }
                if moved && self.sound_wanted() {
                    // Sound starts again from where the picture is, at 1×.
                    self.sound_from_the_frame_due();
                }
                events.extend(request.id.clone().map(|id| Event::Ok { id }));
                events
            }
            Err(error) => {
                magplay_core::log_warn!("a command failed: {}", error.message());
                vec![Event::error(request.id.clone(), &error)]
            }
        }
    }

    /// `window`: the screen's, not the player's. A size below the smallest window is
    /// `bad_value` (PLAN §11: 160×90), and nothing changes.
    fn window(&self, window: &Window) -> Result<Vec<Event>, Error> {
        if let Some(size) = window.size {
            let min = magplay_view::window::MIN_SIZE;
            if size.width < min.width || size.height < min.height {
                let why = format!(
                    "the window can be no smaller than {}x{}, not {}x{}",
                    min.width, min.height, size.width, size.height
                );
                return Err(Error::new(ErrorCode::BadValue, why));
            }
        }
        if let Some(on) = window.fullscreen {
            self.screen.set_fullscreen(if on { FullScreen::On } else { FullScreen::Off });
        }
        if let Some(size) = window.size {
            self.screen.set_size(size);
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
        if self.choice != *self.player.sound() {
            self.choice = self.player.sound().clone();
            self.sound(Control::Choice(self.choice.clone()));
        }
        let rate = self.player.rate();
        if rate != self.rate {
            self.screen.set_rate(rate);
            if self.rate == Rate::Forward1 && self.player.state() == PlayState::Playing {
                // Above 1×, and backwards, there is no sound.
                self.sound(Control::Stop);
            }
            let direction =
                if matches!(rate, Rate::Back1 | Rate::Back2) { Direction::Back } else { Direction::Forward };
            if let Some((feed, _)) = self.feed.as_mut() {
                feed.set_direction(direction);
            }
            self.rate = rate;
        }
        for event in events {
            match event {
                Event::Opened(_) => self.opened(),
                Event::State { state: PlayState::Paused | PlayState::Ended } => self.sound(Control::Stop),
                Event::Closed => {
                    self.feed = None;
                    self.screen.clear();
                    self.screen.show_meters(None);
                    self.screen.set_frames_in_a_second(0);
                    self.sound(Control::Close);
                }
                _ => {}
            }
        }
        if let (Some((feed, colour)), Some(due)) = (self.feed.as_mut(), self.player.frame()) {
            if let Some(frame) = feed.take_due(due) {
                self.screen.show(frame, *colour, std::mem::replace(&mut self.fresh, Fresh::No));
            }
        }
        let overlay = (self.player.overlay_shown(), self.player.readout());
        if overlay != self.overlay {
            self.screen.show_overlay(overlay.0, overlay.1.clone());
            self.overlay = overlay;
        }
    }

    /// How long to wait for a line before ticking: often while playing or a frame is on its
    /// way, seldom at rest.
    fn tick_every(&self) -> Duration {
        let awaiting = self.feed.as_ref().is_some_and(|(feed, _)| feed.is_awaiting());
        if self.player.state() == PlayState::Playing || awaiting {
            TICK
        } else {
            TICK_AT_REST
        }
    }

    /// A clip opened: the feed, the sound thread, and what the window needs to know.
    fn opened(&mut self) {
        let Some((path, info)) = self.player.path().zip(self.player.media()) else { return };
        self.feed = Some((FrameFeed::decoding(path.to_path_buf(), info.clone()), info.video.colour));
        let open =
            Control::Open { path: path.to_path_buf(), info: Box::new(info.clone()), choice: self.choice.clone() };
        self.sound(open);
        if self.sound_wanted() {
            self.sound_from_the_frame_due();
        }
        let rate = info.video.timeline.rate();
        // One second of frames, rounded: 24 at 23.976, 30 at 29.97.
        let second = (u64::from(rate.num()) + u64::from(rate.den()) / 2) / u64::from(rate.den());
        self.screen.set_frames_in_a_second(u32::try_from(second).unwrap_or(u32::MAX));
        let has_audio = !info.audio.is_empty();
        self.screen.show_meters(self.sound.as_ref().filter(|_| has_audio).map(SoundEngine::meters));
    }

    /// Tells the sound thread, if there is one.
    fn sound(&self, control: Control) {
        if let Some(engine) = &self.sound {
            engine.send(control);
        }
    }

    /// Whether sound plays now: playing at 1× (above it the picture runs alone, PLAN §3).
    fn sound_wanted(&self) -> bool {
        self.player.state() == PlayState::Playing && self.player.rate() == Rate::Forward1
    }

    /// Sound from where the picture is.
    fn sound_from_the_frame_due(&self) {
        if let (Some(info), Some(frame)) = (self.player.media(), self.player.frame()) {
            self.sound(Control::Play { seconds: info.video.timeline.seconds_of(frame) });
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
