//! The sound thread: every stream's decoder, the mixer, and the ring to the sink (build plan
//! M2.5).
//!
//! The player thread tells it what to do through [`SoundEngine`]; it answers nothing, and
//! logs what goes wrong. While sound plays, the thread keeps the ring near full, decoding a
//! chunk of the stream that is furthest behind whenever the mixer waits for one. Underruns
//! are counted in the callback and logged here, at most once a second.

use crate::clock::{SoundClock, SoundPosition};
use crate::error::Error;
use crate::media::audio::AudioDecoder;
use crate::media::MediaInfo;
use crate::sound::meters::Meters;
use crate::sound::mixer::{Mixer, SoundChoice};
use crate::sound::ring::{self, Producer};
use crate::sound::{AudioSink, Running, OUT_CHANNELS};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How much sound the ring holds ahead of the device: enough to ride out a late fill, short
/// enough that a pause is heard at once.
const RING_SECONDS: f64 = 0.2;
/// Frames mixed in one go.
const CHUNK_FRAMES: usize = 1024;
/// How long the thread waits for a control message before filling the ring again, while
/// sound plays: a fifth of a chunk, a fortieth of the ring. Stopped, it waits for a message
/// alone (the 2 ms wake-ups of before cost 4 % of a core while paused: the stick, M3's targets).
const FILL_EVERY: Duration = Duration::from_millis(5);
/// How often underruns are logged, at most.
const UNDERRUNS_EVERY: Duration = Duration::from_secs(1);

/// What the player thread tells the sound thread.
#[derive(Debug)]
pub enum Control {
    /// A clip to play sound from; nothing plays until `Play`.
    Open {
        /// The file.
        path: PathBuf,
        /// What it holds.
        info: Box<MediaInfo>,
        /// What is heard.
        choice: SoundChoice,
    },
    /// Play from `seconds` into the clip, at 1×.
    Play {
        /// Seconds into the clip.
        seconds: f64,
    },
    /// Stop playing: the ring drains to silence.
    Stop,
    /// A change of what is heard.
    Choice(SoundChoice),
    /// No clip: nothing to play.
    Close,
}

/// What the player thread reads without asking: the audio clock's parts.
#[derive(Debug)]
pub struct Playhead {
    /// Whether sound is playing now.
    playing: AtomicBool,
    /// The sample the last `Play` started from, at the device's rate.
    base: AtomicU64,
    /// The sink's count of frames played when the last `Play` started.
    played_at_start: AtomicU64,
    /// Frames the sink has played, ever: the sink's own counter, written in its callback.
    played: Arc<AtomicU64>,
    /// Counts up at every `Play`, so a position from before a seek is known for what it is.
    start: AtomicU64,
}

/// The player thread's end of the sound thread.
pub struct SoundEngine {
    control: Sender<Control>,
    playhead: Arc<Playhead>,
    meters: Arc<Meters>,
    rate: u32,
}

impl SoundEngine {
    /// Starts the sound thread on `sink`.
    ///
    /// # Errors
    ///
    /// When the thread cannot be started.
    pub fn spawn(sink: Box<dyn AudioSink>, producer: Producer) -> std::io::Result<Self> {
        let (control, commands) = mpsc::channel();
        let playhead = Arc::new(Playhead {
            playing: AtomicBool::new(false),
            base: AtomicU64::new(0),
            played_at_start: AtomicU64::new(0),
            played: sink.played_counter(),
            start: AtomicU64::new(0),
        });
        let rate = sink.rate();
        let meters = Arc::new(Meters::new());
        let shared = (Arc::clone(&playhead), Arc::clone(&meters));
        std::thread::Builder::new().name("sound".into()).spawn(move || {
            let mut thread = SoundThread {
                sink,
                producer,
                playhead: shared.0,
                meters: shared.1,
                clip: None,
                choice: SoundChoice::default(),
                last_underruns: (0, Instant::now()),
            };
            thread.run(&commands);
        })?;
        Ok(Self { control, playhead, meters, rate })
    }

    /// The ring and a sink's end for a device at `rate`.
    #[must_use]
    pub fn ring_for(rate: u32) -> (Producer, ring::Consumer) {
        let frames = usize::try_from(samples_in(RING_SECONDS, rate)).unwrap_or(CHUNK_FRAMES);
        ring::ring(frames.max(CHUNK_FRAMES) * OUT_CHANNELS)
    }

    /// The device's rate, in frames a second.
    #[must_use]
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Sends a control message. The sound thread ending is logged, not an error here: sound
    /// is not what the host is waiting on.
    pub fn send(&self, control: Control) {
        if self.control.send(control).is_err() {
            crate::log_warn!("the sound thread has ended; no sound");
        }
    }

    /// Where sound is now, in seconds into the clip, while it plays; `None` otherwise.
    #[must_use]
    pub fn playhead(&self) -> Option<Duration> {
        self.clock().playhead().map(|p| p.at)
    }

    /// The channel meters, for the view (it reads what the sound thread writes).
    #[must_use]
    pub fn meters(&self) -> Arc<Meters> {
        Arc::clone(&self.meters)
    }

    /// The audio clock, for the player to follow (it reads the same counts).
    #[must_use]
    pub fn clock(&self) -> PlayheadClock {
        PlayheadClock { playhead: Arc::clone(&self.playhead), rate: self.rate }
    }
}

/// The audio clock: the sound thread's counts, read by the player thread.
#[derive(Debug, Clone)]
pub struct PlayheadClock {
    playhead: Arc<Playhead>,
    rate: u32,
}

impl SoundClock for PlayheadClock {
    fn playhead(&self) -> Option<SoundPosition> {
        let p = &self.playhead;
        if !p.playing.load(Ordering::Acquire) {
            return None;
        }
        let start = p.start.load(Ordering::Acquire);
        let played = p.played.load(Ordering::Acquire).saturating_sub(p.played_at_start.load(Ordering::Acquire));
        let samples = p.base.load(Ordering::Acquire).saturating_add(played);
        Some(SoundPosition { start, at: Duration::from_secs_f64(samples as f64 / f64::from(self.rate)) })
    }
}

/// The streams of the clip open, decoded in step.
struct OpenClip {
    path: PathBuf,
    info: MediaInfo,
    decoders: Vec<Option<AudioDecoder>>,
    mixer: Mixer,
    playing: bool,
    /// Whether the next push into the ring is the first since `Play`: the playhead's start.
    first_push: bool,
}

struct SoundThread {
    sink: Box<dyn AudioSink>,
    producer: Producer,
    playhead: Arc<Playhead>,
    meters: Arc<Meters>,
    clip: Option<OpenClip>,
    choice: SoundChoice,
    last_underruns: (u64, Instant),
}

impl SoundThread {
    fn run(&mut self, commands: &Receiver<Control>) {
        loop {
            let playing = self.clip.as_ref().is_some_and(|c| c.playing);
            let next = if playing {
                commands.recv_timeout(FILL_EVERY)
            } else {
                commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match next {
                Ok(control) => self.control(control),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.fill();
            self.log_underruns();
        }
    }

    fn control(&mut self, control: Control) {
        match control {
            Control::Open { path, info, choice } => {
                self.choice = choice;
                self.stop();
                let counts: Vec<usize> = info.audio.iter().map(|a| usize::try_from(a.channels).unwrap_or(0)).collect();
                let mut mixer = Mixer::new(&counts, 0, self.choice.clone());
                mixer.meter_on(Arc::clone(&self.meters));
                let decoders = (0..info.audio.len()).map(|_| None).collect();
                self.clip = Some(OpenClip { path, info: *info, decoders, mixer, playing: false, first_push: false });
            }
            Control::Play { seconds } => self.play(seconds),
            Control::Stop => self.stop(),
            Control::Choice(choice) => {
                self.choice = choice.clone();
                if let Some(clip) = &mut self.clip {
                    clip.mixer.set_choice(choice);
                }
            }
            Control::Close => {
                self.stop();
                self.clip = None;
                self.meters.reset(0);
            }
        }
    }

    /// Starts sound from `seconds` into the clip: every stream decoded afresh from there,
    /// the mixer at that position, the sink running.
    fn play(&mut self, seconds: f64) {
        let rate = self.sink.rate();
        let Some(clip) = &mut self.clip else { return };
        let position = samples_in(seconds, rate);
        clip.mixer = Mixer::new(
            &clip.info.audio.iter().map(|a| usize::try_from(a.channels).unwrap_or(0)).collect::<Vec<_>>(),
            position,
            self.choice.clone(),
        );
        clip.mixer.meter_on(Arc::clone(&self.meters));
        for (stream, slot) in (0u32..).zip(&mut clip.decoders) {
            *slot = match AudioDecoder::open_at(&clip.path, &clip.info, stream, rate, seconds) {
                Ok(decoder) => Some(decoder),
                Err(e) => {
                    crate::log_warn!("audio stream {stream} is silent: {}", e.message());
                    clip.mixer.ended(stream);
                    None
                }
            };
        }
        clip.playing = true;
        clip.first_push = true;
        // The ring may still hold the sound of the place before (a seek while playing): the
        // callback passes over it. The playhead starts counting at the first new samples
        // (`fill`), so neither the stale sound nor the silence until then is counted as
        // played; before that, the clock says nothing (M3's finding 2, 24 December 2026).
        self.producer.discard();
        self.playhead.playing.store(false, Ordering::Release);
        self.playhead.base.store(position, Ordering::Release);
        self.sink.set_running(Running::Yes);
        if clip.decoders.iter().all(Option::is_none) {
            // Nothing will be pushed: time passes from now, silent.
            clip.first_push = false;
            Self::playhead_starts(&self.playhead, self.sink.played());
        }
        self.fill();
    }

    /// The playhead starts at the first new samples in the ring: `played_at_start` is the
    /// sink's count as they go in, plus what the ring held ahead of them.
    fn playhead_starts(playhead: &Playhead, played_at_start: u64) {
        playhead.played_at_start.store(played_at_start, Ordering::Release);
        playhead.start.fetch_add(1, Ordering::AcqRel);
        playhead.playing.store(true, Ordering::Release);
    }

    fn stop(&mut self) {
        // Silence shows as silence: the held peaks go.
        self.meters.reset(self.meters.count());
        self.playhead.playing.store(false, Ordering::Release);
        self.sink.set_running(Running::No);
        if let Some(clip) = &mut self.clip {
            clip.playing = false;
        }
    }

    /// Keeps the ring near full while playing: at most a ring's worth a call, so a reader
    /// that drains as fast as the mixer fills cannot keep control messages waiting.
    fn fill(&mut self) {
        let Some(clip) = &mut self.clip else { return };
        if !clip.playing {
            return;
        }
        let mut buffer = [0.0f32; CHUNK_FRAMES * OUT_CHANNELS];
        let mut budget = self.producer.capacity() / OUT_CHANNELS;
        loop {
            let free_frames = self.producer.free() / OUT_CHANNELS;
            if free_frames < CHUNK_FRAMES || budget < CHUNK_FRAMES {
                return;
            }
            let ready = clip.mixer.ready();
            if ready == 0 {
                if !decode_one(clip) {
                    return;
                }
                continue;
            }
            if ready == usize::MAX && clip.decoders.iter().all(Option::is_none) {
                // Every stream has ended and was mixed out: the sound of the clip is over.
                crate::log_debug!("the clip's sound has ended");
                clip.playing = false;
                return;
            }
            let frames = ready.min(free_frames).min(CHUNK_FRAMES);
            clip.mixer.mix_into(&mut buffer[..frames * OUT_CHANNELS]);
            // Where the sink's count stands as the first new samples go in, read before the
            // push: once they are in, the callback may play them at any moment.
            let start = (self.sink.played(), (self.producer.held() / OUT_CHANNELS) as u64);
            self.producer.push(&buffer[..frames * OUT_CHANNELS]);
            if std::mem::take(&mut clip.first_push) {
                Self::playhead_starts(&self.playhead, start.0.saturating_add(start.1));
            }
            budget -= frames;
        }
    }

    fn log_underruns(&mut self) {
        let now = self.sink.underruns();
        let (last, at) = self.last_underruns;
        if now > last && at.elapsed() >= UNDERRUNS_EVERY {
            crate::log_warn!("sound underran {} times (the ring was short)", now - last);
            self.last_underruns = (now, Instant::now());
        }
    }
}

/// Decodes one chunk of the stream furthest behind into the mixer; `false` when no stream
/// has more.
fn decode_one(clip: &mut OpenClip) -> bool {
    let behind = clip
        .decoders
        .iter()
        .enumerate()
        .filter(|(_, d)| d.is_some())
        .map(|(i, _)| i)
        .min_by_key(|&i| clip.mixer.buffered(i));
    let Some(index) = behind else { return false };
    let stream = u32::try_from(index).unwrap_or(u32::MAX);
    let result = clip.decoders[index].as_mut().map(AudioDecoder::next_chunk);
    match result {
        Some(Ok(Some(chunk))) => clip.mixer.push(&chunk),
        Some(Ok(None)) => {
            clip.mixer.ended(stream);
            clip.decoders[index] = None;
        }
        Some(Err(e)) => {
            crate::log_warn!("audio stream {stream} stopped: {}", e.message());
            clip.mixer.ended(stream);
            clip.decoders[index] = None;
        }
        None => return false,
    }
    true
}

/// The sample at `rate` that `seconds` falls on, rounded to nearest; 0 for a time before the
/// start.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to 0 and rounded first")]
fn samples_in(seconds: f64, rate: u32) -> u64 {
    (seconds.max(0.0) * f64::from(rate)).round() as u64
}

/// A sink's error is `no_device`; the player goes on silent (PLAN §4).
pub fn no_device(error: &Error) -> Error {
    Error::new(error.code(), format!("{}; playing silent", error.message()))
}

#[cfg(test)]
mod tests;
