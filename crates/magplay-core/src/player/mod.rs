//! The player: the one place playback state changes (rulebook §13; build plan M1.5).
//!
//! A [`Player`] changes only by [`Player::apply`]ing a [`Command`] (the protocol's, or a
//! key's, which is the same) and by [`Player::tick`], which reads its [`Clock`] and works out
//! the frame that is due. Each returns the events the host must hear, in order. It decodes
//! and draws nothing: the frame it names is fetched and shown by others.
//!
//! While playing at 1×, frame `n` is due from the moment its time stamp is reached, counted
//! from where play started on the clock (`Timeline::pts_after`, rounded down). `position`
//! goes out on every change while paused, and at most every [`POSITION_EVERY`] while playing.
//! Seeking, stepping, other speeds, looping and sound come in later steps; until then those
//! commands get an error naming their step.

use crate::clock::{Clock, SoundClock};
use crate::command::event::{Event, Opened, PlayState, Position};
use crate::command::{Audio, Command, Open, Rate, Seek, SeekTo};
use crate::error::{Error, ErrorCode};
use crate::media::{self, MediaInfo};
use crate::player::readout::{Overlay, Readout};
use crate::sound::mixer::SoundChoice;
use crate::time::timecode::{ClipTimecode, Timecode};
use crate::time::{FrameNumber, Timeline};
use std::path::PathBuf;
use std::time::Duration;

/// While playing, at most one `position` event this often: 10 a second (PLAN §4).
pub const POSITION_EVERY: Duration = Duration::from_millis(100);

/// The clip that is open.
struct Clip {
    path: PathBuf,
    info: MediaInfo,
    /// Frame 0's timecode and the count it runs in: the file's tag, else the host's
    /// `start_tc`, else none (PLAN §2).
    timecode: Option<ClipTimecode>,
    /// The host's title, from `open` or `overlay`.
    title: Option<String>,
}

impl Clip {
    /// The last frame; frame 0 for a clip of no frames.
    fn last(&self) -> FrameNumber {
        FrameNumber(self.info.video.frames.saturating_sub(1))
    }
}

/// Where play started: the frame then, and the clock's time then.
#[derive(Debug, Clone, Copy)]
struct Anchor {
    frame: FrameNumber,
    at: Duration,
}

/// Which clock the frame due follows (PLAN §3; build plan M2.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Master {
    /// The monotonic clock, from the anchor.
    Monotonic,
    /// The audio clock: sound plays at 1×, not muted.
    Sound,
}

/// Whether the clip plays again from frame 0 after its last frame (`loop`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Looping {
    /// The frame after the last is frame 0.
    On,
    /// After the last frame playback ends.
    Off,
}

/// Playback state and its rules.
pub struct Player {
    clock: Box<dyn Clock>,
    /// The audio clock, when there is sound.
    sound_clock: Option<Box<dyn SoundClock>>,
    master: Master,
    /// The start of play whose sound positions are stale: the one before a seek or a new
    /// play, until the sound thread has started again.
    stale_sound: Option<u64>,
    /// The start of play the sound clock last gave, used or not.
    sound_start: Option<u64>,
    /// What is heard: kept from one `open` to the next (PLAN §11).
    sound: SoundChoice,
    /// The shuttle rate while playing (`Pause` otherwise).
    rate: Rate,
    /// Whether the overlay is drawn: kept from one clip to the next.
    overlay: Overlay,
    /// Whether the clip loops: kept from one clip to the next.
    looping: Looping,
    /// Whether playback went round from the last frame to frame 0 since last asked.
    wrapped: bool,
    clip: Option<Clip>,
    state: PlayState,
    frame: FrameNumber,
    anchor: Option<Anchor>,
    last_position: Option<Duration>,
}

impl Player {
    /// A player with no clip, timing playback by `clock`.
    #[must_use]
    pub fn new(clock: Box<dyn Clock>) -> Self {
        Self {
            clock,
            sound_clock: None,
            master: Master::Monotonic,
            stale_sound: None,
            sound_start: None,
            sound: SoundChoice::default(),
            rate: Rate::Pause,
            overlay: Overlay::Shown,
            looping: Looping::Off,
            wrapped: false,
            clip: None,
            state: PlayState::Paused,
            frame: FrameNumber(0),
            anchor: None,
            last_position: None,
        }
    }

    /// The frame to show now; `None` with no clip open.
    #[must_use]
    pub fn frame(&self) -> Option<FrameNumber> {
        self.clip.as_ref().map(|_| self.frame)
    }

    /// Playing, paused or ended.
    #[must_use]
    pub fn state(&self) -> PlayState {
        self.state
    }

    /// What the open clip holds; `None` with no clip open.
    #[must_use]
    pub fn media(&self) -> Option<&MediaInfo> {
        self.clip.as_ref().map(|c| &c.info)
    }

    /// The open clip's path.
    #[must_use]
    pub fn path(&self) -> Option<&std::path::Path> {
        self.clip.as_ref().map(|c| c.path.as_path())
    }

    /// Applies `command` and gives the events it causes, in order.
    ///
    /// # Errors
    ///
    /// The command's own errors: `bad_value` for a value out of range or with no clip open;
    /// `not_found`, `unreadable` or `no_video` from `open`; `bad_command` for a command whose
    /// step is not built yet. The state is unchanged after an error.
    pub fn apply(&mut self, command: &Command) -> Result<Vec<Event>, Error> {
        command.validate()?;
        match command {
            Command::Open(open) => self.open(open),
            Command::Play => self.play(),
            Command::Pause => self.pause(),
            Command::Toggle if self.state == PlayState::Playing => self.pause(),
            Command::Toggle => self.play(),
            Command::Rate { value: Rate::Pause } => self.pause(),
            Command::Rate { value: Rate::Forward1 } => self.play(),
            Command::Rate { value: rate } => self.shuttle(*rate),
            Command::Close => Ok(self.close()),
            Command::Quit => Ok(Vec::new()),
            Command::Seek(seek) => self.seek(seek),
            Command::Step { frames } => self.step(*frames),
            Command::Loop { on: true } => Ok(self.set_looping(Looping::On)),
            Command::Loop { on: false } => Ok(self.set_looping(Looping::Off)),
            Command::Audio(audio) => self.audio(audio),
            Command::Overlay { on: true, title } => Ok(self.overlay(Overlay::Shown, title.as_deref())),
            Command::Overlay { on: false, title } => Ok(self.overlay(Overlay::Hidden, title.as_deref())),
            // The loop's: the window keeps the list. Here, nothing to do.
            Command::Keys { .. } => Ok(Vec::new()),
            Command::Window(_) => Err(not_built("M4.3")),
        }
    }

    /// `overlay`: shows or hides it, and with `title`, renames the open clip. A title with no
    /// clip open is kept for none: the next `open` brings its own.
    fn overlay(&mut self, shown: Overlay, title: Option<&str>) -> Vec<Event> {
        self.overlay = shown;
        if let (Some(clip), Some(title)) = (self.clip.as_mut(), title) {
            clip.title = Some(title.to_string());
        }
        Vec::new()
    }

    /// `loop`: whether the clip plays again from frame 0 after its last frame. Kept from
    /// one clip to the next. Turned on after the end, the clip stays ended until `play`.
    fn set_looping(&mut self, looping: Looping) -> Vec<Event> {
        self.looping = looping;
        Vec::new()
    }

    /// Whether the clip loops.
    #[must_use]
    pub fn looping(&self) -> Looping {
        self.looping
    }

    /// Whether playback went round to frame 0 since this was last asked: sound starts
    /// again from the picture then.
    pub fn take_wrapped(&mut self) -> bool {
        std::mem::take(&mut self.wrapped)
    }

    /// Whether the overlay is drawn.
    #[must_use]
    pub fn overlay_shown(&self) -> Overlay {
        self.overlay
    }

    /// What the overlay shows: `None` when it is hidden or no clip is open.
    #[must_use]
    pub fn readout(&self) -> Option<Readout> {
        let clip = self.clip.as_ref().filter(|_| self.overlay == Overlay::Shown)?;
        Some(Readout {
            tc: clip.timecode.map(|t| t.of_frame(self.frame.0).to_string()),
            frame: self.frame,
            frames: clip.info.video.frames,
            seconds: clip.info.video.timeline.seconds_of(self.frame),
            state: self.state,
            rate: self.rate(),
            title: clip.title.clone(),
        })
    }

    /// Gives the player the audio clock to follow while sound plays at 1×.
    pub fn set_sound_clock(&mut self, clock: Box<dyn SoundClock>) {
        self.sound_clock = Some(clock);
    }

    /// What is heard.
    #[must_use]
    pub fn sound(&self) -> &SoundChoice {
        &self.sound
    }

    /// `audio`: changes what is heard. A channel the open clip does not have is `bad_value`;
    /// with no clip open any channel may be chosen, for the clip to come.
    fn audio(&mut self, audio: &Audio) -> Result<Vec<Event>, Error> {
        if let (Some(channels), Some(clip)) = (&audio.channels, &self.clip) {
            let count = clip.info.channels().len();
            if let Some(bad) = channels.iter().find(|c| usize::try_from(c.0).map_or(true, |c| c >= count)) {
                let message = format!("channel {} is not one of the clip's {count}", bad.0);
                return Err(Error::new(ErrorCode::BadValue, message));
            }
        }
        self.sound = self.sound.with(audio);
        Ok(Vec::new())
    }

    /// Reads the clock and gives the events of what changed: a new frame due, the end.
    pub fn tick(&mut self) -> Vec<Event> {
        let (Some(clip), Some(anchor)) = (&self.clip, self.anchor) else { return Vec::new() };
        let now = self.clock.now();
        if matches!(self.rate, Rate::Back1 | Rate::Back2) {
            return self.tick_back(now, anchor);
        }
        let timeline = clip.info.video.timeline;
        // Whatever sound says is noted, so a start of play seen before is known as stale later.
        let playhead = self.sound_clock.as_ref().and_then(|c| c.playhead());
        if let Some(p) = &playhead {
            self.sound_start = Some(p.start);
        }
        // Sound is the master only at 1×, unmuted (PLAN §3), and not from before a seek or
        // a start of play that the sound thread has not caught up with.
        let at_1x = self.rate == Rate::Forward1;
        let playhead = playhead.filter(|p| at_1x && !self.sound.mute && Some(p.start) != self.stale_sound);
        let due = match playhead {
            Some(playhead) => {
                self.master = Master::Sound;
                // Never back: if sound started a little late, the picture waits for it.
                frame_at(timeline, FrameNumber(0), playhead.at).unwrap_or(self.frame).max(self.frame)
            }
            None => {
                if self.master == Master::Sound {
                    // Hand-over to the monotonic clock: from the frame shown, now, with no jump.
                    self.master = Master::Monotonic;
                    self.anchor = Some(Anchor { frame: self.frame, at: now });
                }
                let anchor = self.anchor.unwrap_or(anchor);
                // Above 1× the clock runs faster: frames are skipped, never shown late.
                let elapsed = now.saturating_sub(anchor.at) * u32::from(self.speed());
                frame_at(timeline, anchor.frame, elapsed).unwrap_or(anchor.frame)
            }
        };
        let last = clip.last();
        if due > last && self.looping == Looping::On {
            return self.wrap(due, now);
        }
        if due > last {
            self.frame = last;
            self.anchor = None;
            self.master = Master::Monotonic;
            self.state = PlayState::Ended;
            let position = self.position(now);
            self.rate = Rate::Pause;
            return vec![position, Event::State { state: PlayState::Ended }];
        }
        self.moved_to(due, now)
    }

    /// Playing backwards (build plan M4.1): the frame due is as many frames before the
    /// anchor's as the clock has run, times the speed. At frame 0 playback pauses there
    /// (PLAN §11, 24 December 2026), or goes round to the last frame when looping.
    fn tick_back(&mut self, now: Duration, anchor: Anchor) -> Vec<Event> {
        let Some(clip) = &self.clip else { return Vec::new() };
        let timeline = clip.info.video.timeline;
        let elapsed = now.saturating_sub(anchor.at) * u32::from(self.speed());
        let gone = frame_at(timeline, FrameNumber(0), elapsed).map_or(0, |f| f.0);
        if gone > anchor.frame.0 && self.looping == Looping::On {
            let frames = clip.info.video.frames.max(1);
            let last = clip.last();
            let wrapped = FrameNumber(last.0.saturating_sub((gone - anchor.frame.0 - 1) % frames));
            let since =
                Duration::from_secs_f64(timeline.seconds_of(FrameNumber(last.0 - wrapped.0)) / f64::from(self.speed()));
            self.anchor = Some(Anchor { frame: last, at: now.saturating_sub(since) });
            self.wrapped = true;
            self.frame = wrapped;
            return vec![self.position(now)];
        }
        if gone > anchor.frame.0 {
            self.frame = FrameNumber(0);
            self.anchor = None;
            self.state = PlayState::Paused;
            let position = self.position(now);
            self.rate = Rate::Pause;
            return vec![position, Event::State { state: PlayState::Paused }];
        }
        self.moved_to(FrameNumber(anchor.frame.0 - gone), now)
    }

    /// The frame due is `due`: `position` when it changed, at most every `POSITION_EVERY`.
    fn moved_to(&mut self, due: FrameNumber, now: Duration) -> Vec<Event> {
        if due == self.frame {
            return Vec::new();
        }
        self.frame = due;
        let quiet = self.last_position.is_some_and(|at| now.saturating_sub(at) < POSITION_EVERY);
        if quiet {
            Vec::new()
        } else {
            vec![self.position(now)]
        }
    }

    /// Round again: the frame after the last is frame 0, and the clock runs on with no gap,
    /// so the anchor moves to where frame 0 was due. Sound starts again from there (the loop
    /// restarts it, as after a seek); what it said before is stale.
    fn wrap(&mut self, due: FrameNumber, now: Duration) -> Vec<Event> {
        let Some(clip) = &self.clip else { return Vec::new() };
        let timeline = clip.info.video.timeline;
        let wrapped = FrameNumber(due.0 % clip.info.video.frames.max(1));
        let since = Duration::from_secs_f64(timeline.seconds_of(wrapped) / f64::from(self.speed()));
        self.anchor = Some(Anchor { frame: FrameNumber(0), at: now.saturating_sub(since) });
        self.master = Master::Monotonic;
        self.stale_sound = self.sound_start;
        self.wrapped = true;
        self.frame = wrapped;
        vec![self.position(now)]
    }

    /// A `position` event for the frame shown, noting when it went out.
    fn position(&mut self, now: Duration) -> Event {
        self.last_position = Some(now);
        let seconds = self.clip.as_ref().map_or(0.0, |c| c.info.video.timeline.seconds_of(self.frame));
        let tc = self.clip.as_ref().and_then(|c| c.timecode).map(|t| t.of_frame(self.frame.0).to_string());
        let rate = if self.state == PlayState::Playing { self.rate } else { Rate::Pause };
        Event::Position(Position { frame: self.frame, seconds, tc, rate })
    }

    fn open(&mut self, open: &Open) -> Result<Vec<Event>, Error> {
        let path = PathBuf::from(&open.path);
        let info = media::probe(&path)?;
        let opened: Opened = info.opened(&open.path);
        let timecode = clip_timecode(&info, open.start_tc.as_deref(), &open.path)?;
        let clip = Clip { path, info, timecode, title: open.title.clone() };
        // Rulebook §16: a frame past the last is clamped, and the clamp shows in `position`.
        self.frame = open.frame.unwrap_or(FrameNumber(0)).min(clip.last());
        self.clip = Some(clip);
        self.state = PlayState::Paused;
        self.anchor = None;
        crate::log_info!("opened {} ({} frames at {})", open.path, opened.frames, opened.fps);
        let mut events = vec![Event::Opened(opened)];
        if open.play == Some(true) {
            events.extend(self.play()?);
        } else {
            events.push(Event::State { state: PlayState::Paused });
            events.push(self.position(self.clock.now()));
        }
        Ok(events)
    }

    /// `play`, and `rate` 1: plays at 1× from here; already playing at 1× changes nothing.
    fn play(&mut self) -> Result<Vec<Event>, Error> {
        if self.clip.is_none() {
            return Err(no_clip());
        }
        if self.state == PlayState::Playing && self.rate == Rate::Forward1 {
            return Ok(Vec::new());
        }
        self.shuttle(Rate::Forward1)
    }

    /// `rate` 1, 2, 4 or 8: plays forward at that speed, from here (after the end, from
    /// frame 0); −1 or −2: backwards, from here (at frame 0, from the last frame). Already
    /// playing, the new speed counts from the frame due now.
    fn shuttle(&mut self, rate: Rate) -> Result<Vec<Event>, Error> {
        let Some(clip) = &self.clip else { return Err(no_clip()) };
        let back = matches!(rate, Rate::Back1 | Rate::Back2);
        let last = clip.last();
        let mut events = Vec::new();
        if self.state == PlayState::Playing {
            // From the frame due now: the new speed counts from here.
            events = self.tick();
            events.retain(|e| !matches!(e, Event::Position(_)));
            if self.state == PlayState::Ended && !back {
                return Ok(events);
            }
            if self.state != PlayState::Playing {
                // The end going forward, or the start going backwards, this very tick: the
                // host hears of neither, since play goes straight on the other way.
                events.clear();
                self.state = PlayState::Playing;
            }
        } else {
            if !back && self.frame >= last {
                self.frame = FrameNumber(0);
            }
            if back && self.frame == FrameNumber(0) {
                self.frame = last;
            }
            self.state = PlayState::Playing;
            events.push(Event::State { state: PlayState::Playing });
        }
        let now = self.clock.now();
        self.anchor = Some(Anchor { frame: self.frame, at: now });
        self.master = Master::Monotonic;
        self.rate = rate;
        // Sound starts again from here (the loop restarts it); what it said before is stale.
        self.stale_sound = self.sound_start;
        events.push(self.position(now));
        Ok(events)
    }

    /// The shuttle rate while playing; `Pause` otherwise.
    #[must_use]
    pub fn rate(&self) -> Rate {
        if self.state == PlayState::Playing {
            self.rate
        } else {
            Rate::Pause
        }
    }

    /// How many times faster than real time the picture moves.
    fn speed(&self) -> u8 {
        i8::from(self.rate).unsigned_abs().max(1)
    }

    /// `step`: pauses (if playing), then moves `frames` on (back for a negative count),
    /// clamped at frame 0 and the last frame.
    fn step(&mut self, frames: i64) -> Result<Vec<Event>, Error> {
        let Some(clip) = &self.clip else { return Err(no_clip()) };
        let last = clip.last();
        let mut events = Vec::new();
        if self.state == PlayState::Playing {
            events = self.pause()?;
            events.retain(|e| !matches!(e, Event::Position(_)));
        }
        self.state = PlayState::Paused;
        let target = i128::from(self.frame.0) + i128::from(frames);
        self.frame = FrameNumber(u64::try_from(target.clamp(0, i128::from(last.0))).unwrap_or(0));
        events.push(self.position(self.clock.now()));
        Ok(events)
    }

    /// `seek`: goes to a frame and shows it, paused or playing (at its rate) as before. The host's `tc`
    /// waits for timecode (M3.5).
    fn seek(&mut self, seek: &Seek) -> Result<Vec<Event>, Error> {
        let Some(clip) = &self.clip else { return Err(no_clip()) };
        let target = match seek.target()? {
            SeekTo::Frame(frame) => frame,
            SeekTo::Seconds(seconds) => {
                if !seconds.is_finite() || seconds < 0.0 {
                    return Err(Error::new(ErrorCode::BadValue, format!("seconds must be 0 or more, not {seconds}")));
                }
                clip.info.video.timeline.frame_at_seconds(seconds).ok_or_else(|| {
                    Error::new(ErrorCode::BadValue, format!("{seconds} s is past any frame of this clip"))
                })?
            }
            SeekTo::Timecode(text) => {
                let Some(timecode) = clip.timecode else {
                    return Err(Error::new(
                        ErrorCode::BadValue,
                        "this clip has no timecode: seek by frame or seconds".to_string(),
                    ));
                };
                FrameNumber(timecode.frame_of(text.parse()?)?)
            }
        };
        // Rulebook §16: past the last frame is the last frame, and `position` shows it.
        self.frame = target.min(clip.last());
        let now = self.clock.now();
        if self.state == PlayState::Playing {
            // Play goes on from here: the clocks start again at this frame.
            self.anchor = Some(Anchor { frame: self.frame, at: now });
            self.master = Master::Monotonic;
            self.stale_sound = self.sound_start;
        } else if self.state == PlayState::Ended {
            self.state = PlayState::Paused;
            self.rate = Rate::Pause;
        }
        Ok(vec![self.position(now)])
    }

    fn pause(&mut self) -> Result<Vec<Event>, Error> {
        if self.clip.is_none() {
            return Err(no_clip());
        }
        if self.state == PlayState::Paused {
            return Ok(Vec::new());
        }
        let mut events = self.tick();
        if self.state == PlayState::Ended {
            return Ok(events);
        }
        self.anchor = None;
        self.master = Master::Monotonic;
        self.state = PlayState::Paused;
        self.rate = Rate::Pause;
        events.retain(|e| !matches!(e, Event::Position(_)));
        events.push(Event::State { state: PlayState::Paused });
        events.push(self.position(self.clock.now()));
        Ok(events)
    }

    fn close(&mut self) -> Vec<Event> {
        self.clip = None;
        self.anchor = None;
        self.master = Master::Monotonic;
        self.state = PlayState::Paused;
        self.frame = FrameNumber(0);
        vec![Event::Closed]
    }
}

/// The clip's timecode: the file's tag wins, else the host's `start_tc`, else none. A tag
/// that cannot be read is logged and passed over (the file's fault, not the host's); a
/// `start_tc` that will not do is the host's `bad_value`.
fn clip_timecode(info: &MediaInfo, start_tc: Option<&str>, path: &str) -> Result<Option<ClipTimecode>, Error> {
    let rate = info.video.timeline.rate();
    if let Some(tag) = &info.timecode {
        match tag.parse::<Timecode>().and_then(|tc| ClipTimecode::new(tc, rate)) {
            Ok(timecode) => return Ok(Some(timecode)),
            Err(e) => crate::log_warn!("{path}: the timecode tag {tag:?} is not used: {}", e.message()),
        }
    }
    start_tc.map(|text| ClipTimecode::new(text.parse()?, rate)).transpose()
}

/// The frame showing `elapsed` after frame `from` started.
fn frame_at(timeline: Timeline, from: FrameNumber, elapsed: Duration) -> Option<FrameNumber> {
    let start = timeline.pts_of(from)?;
    timeline.frame_showing_at(timeline.pts_after(start, elapsed)?)
}

fn no_clip() -> Error {
    Error::new(ErrorCode::BadValue, "no clip is open")
}

/// The error for a command whose build step has not been reached. The host knows which
/// command it sent; the message names the step.
fn not_built(step: &str) -> Error {
    Error::new(ErrorCode::BadCommand, format!("this command is not built yet (build plan {step})"))
}

pub mod cache;
pub mod feed;
pub mod readout;

#[cfg(test)]
mod tests;
