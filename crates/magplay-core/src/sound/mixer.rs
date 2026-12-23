//! The mixer: from every stream's samples to the stereo frames the ring carries (build plan
//! M2.4; PLAN §4 `audio`, §11 `lr`).
//!
//! The logger's choice is a [`SoundChoice`]: which flat channels are heard, how they reach
//! the two sides, the volume, and mute. `mix` puts every chosen channel on both sides; `lr`
//! puts them left, right, left… in camera order (by flat number), and one channel alone on
//! both sides. Each side's channels share the same gain, 1/√n for n of them, so n channels
//! together are no louder than one. Volume scales the result; mute gives silence but time
//! still passes. Each stream's samples wait in their own buffer until every chosen stream
//! has reached the mixer's position, so the sides never drift apart.

use crate::command::{Audio, ChannelMap, FlatChannel};
use crate::media::audio::AudioChunk;
use crate::sound::meters::Meters;
use std::collections::VecDeque;
use std::sync::Arc;

/// What is heard: the logger's choice, kept from one `open` to the next (PLAN §11).
#[derive(Debug, Clone, PartialEq)]
pub struct SoundChoice {
    /// The channels heard, by flat number; `None` for every channel.
    pub channels: Option<Vec<FlatChannel>>,
    /// How they reach the speakers.
    pub map: ChannelMap,
    /// 0 (silent) to 2 (twice the recorded level).
    pub volume: f64,
    /// Whether sound is muted.
    pub mute: bool,
}

impl Default for SoundChoice {
    /// Every channel, mixed to both sides, at the recorded level, not muted.
    fn default() -> Self {
        Self { channels: None, map: ChannelMap::Mix, volume: 1.0, mute: false }
    }
}

impl SoundChoice {
    /// The choice after an `audio` command: each field given replaces the one kept.
    #[must_use]
    pub fn with(&self, audio: &Audio) -> Self {
        Self {
            channels: audio.channels.clone().or_else(|| self.channels.clone()),
            map: audio.map.unwrap_or(self.map),
            volume: audio.volume.unwrap_or(self.volume),
            mute: audio.mute.unwrap_or(self.mute),
        }
    }
}

/// One stream's samples waiting to be mixed, planar.
struct StreamBuffer {
    /// The position of the first sample held.
    start: u64,
    planes: Vec<VecDeque<f32>>,
    /// The stream gave its last chunk.
    ended: bool,
}

impl StreamBuffer {
    fn end(&self) -> u64 {
        self.start + self.planes.first().map_or(0, VecDeque::len) as u64
    }

    /// Drops what is before `position`.
    fn drop_before(&mut self, position: u64) {
        let drop = usize::try_from(position.saturating_sub(self.start)).unwrap_or(usize::MAX);
        for plane in &mut self.planes {
            let drop = drop.min(plane.len());
            plane.drain(..drop);
        }
        self.start = self.start.max(position);
    }

    /// The sample of `channel` at `position`, if held.
    fn sample(&self, channel: usize, position: u64) -> Option<f32> {
        let at = usize::try_from(position.checked_sub(self.start)?).ok()?;
        self.planes.get(channel)?.get(at).copied()
    }
}

/// Where a flat channel's samples come from, and which sides it goes to.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Route {
    stream: usize,
    channel: usize,
    left: f32,
    right: f32,
}

/// Mixes every stream of one clip into stereo frames at the mixer's position.
pub struct Mixer {
    /// Each flat channel's stream and channel within it.
    layout: Vec<(usize, usize)>,
    streams: Vec<StreamBuffer>,
    routes: Vec<Route>,
    choice: SoundChoice,
    /// The position of the next frame to mix, at the device's rate.
    position: u64,
    /// Every channel's peak, for the view.
    meters: Arc<Meters>,
}

impl Mixer {
    /// A mixer for a clip whose streams have `channels_per_stream` channels each, starting at
    /// `position`, with `choice`.
    #[must_use]
    pub fn new(channels_per_stream: &[usize], position: u64, choice: SoundChoice) -> Self {
        let mut layout = Vec::new();
        for (stream, &count) in channels_per_stream.iter().enumerate() {
            layout.extend((0..count).map(|channel| (stream, channel)));
        }
        let streams = channels_per_stream
            .iter()
            .map(|&count| StreamBuffer { start: position, planes: vec![VecDeque::new(); count], ended: false })
            .collect();
        let mut mixer = Self { layout, streams, routes: Vec::new(), choice, position, meters: Arc::new(Meters::new()) };
        mixer.meters.reset(mixer.layout.len());
        mixer.route();
        mixer
    }

    /// Meters the channels on `meters` (shared with the view) instead of its own.
    pub fn meter_on(&mut self, meters: Arc<Meters>) {
        meters.reset(self.layout.len());
        self.meters = meters;
    }

    /// The meters.
    #[must_use]
    pub fn meters(&self) -> &Arc<Meters> {
        &self.meters
    }

    /// The choice in force.
    #[must_use]
    pub fn choice(&self) -> &SoundChoice {
        &self.choice
    }

    /// Changes what is heard from the next frame on.
    pub fn set_choice(&mut self, choice: SoundChoice) {
        self.choice = choice;
        self.route();
    }

    /// The position of the next frame to mix.
    #[must_use]
    pub fn position(&self) -> u64 {
        self.position
    }

    /// Takes a stream's samples. Samples before the mixer's position are dropped without a
    /// word: a decoder started at a position gives a little from before it first. A gap
    /// forward is silence; a step back with an overlap means what was held is stale.
    pub fn push(&mut self, chunk: &AudioChunk) {
        let position = self.position;
        let Some(buffer) = usize::try_from(chunk.stream).ok().and_then(|s| self.streams.get_mut(s)) else {
            crate::log_warn!("samples for audio stream {} the clip does not have; dropped", chunk.stream);
            return;
        };
        let chunk_end = chunk.start.saturating_add(chunk.samples() as u64);
        if chunk_end <= position {
            return;
        }
        let end = buffer.end();
        let from = if chunk.start < end {
            if end > position {
                crate::log_debug!(
                    "audio stream {} steps back from sample {end} to {}; what was held is stale",
                    chunk.stream,
                    chunk.start
                );
                for plane in &mut buffer.planes {
                    plane.clear();
                }
                buffer.start = chunk.start.max(position);
            }
            // The part before where we are is not needed.
            usize::try_from(buffer.start.saturating_sub(chunk.start)).unwrap_or(0)
        } else {
            if chunk.start > end {
                crate::log_debug!(
                    "audio stream {} jumps from sample {end} to {}; the gap is silence",
                    chunk.stream,
                    chunk.start
                );
                let gap = usize::try_from(chunk.start - end).unwrap_or(0);
                for plane in &mut buffer.planes {
                    plane.extend(std::iter::repeat_n(0.0, gap));
                }
            }
            0
        };
        for (plane, got) in buffer.planes.iter_mut().zip(&chunk.planes) {
            plane.extend(got.get(from..).unwrap_or(&[]));
        }
        buffer.drop_before(position);
    }

    /// Marks a stream as having given its last chunk: silence from there on.
    pub fn ended(&mut self, stream: u32) {
        if let Some(buffer) = usize::try_from(stream).ok().and_then(|s| self.streams.get_mut(s)) {
            buffer.ended = true;
        }
    }

    /// How many samples of `stream` are held beyond the mixer's position.
    #[must_use]
    pub fn buffered(&self, stream: usize) -> u64 {
        self.streams.get(stream).map_or(0, |b| b.end().saturating_sub(self.position))
    }

    /// How many frames can be mixed now: every heard stream has them, or has ended.
    #[must_use]
    pub fn ready(&self) -> usize {
        let heard: Vec<usize> = self.routes.iter().map(|r| r.stream).collect();
        self.streams
            .iter()
            .enumerate()
            .filter(|(i, b)| heard.contains(i) && !b.ended)
            .map(|(_, b)| usize::try_from(b.end().saturating_sub(self.position)).unwrap_or(usize::MAX))
            .min()
            .unwrap_or(usize::MAX)
    }

    /// Mixes the next frames into `out` (interleaved stereo), as many as `out` holds; a stream
    /// that has no sample for a frame is silent there. Advances the position.
    pub fn mix_into(&mut self, out: &mut [f32]) {
        let gain = if self.choice.mute { 0.0 } else { volume_gain(self.choice.volume) };
        let from = self.position;
        for frame in out.chunks_exact_mut(2) {
            let (mut left, mut right) = (0.0, 0.0);
            for route in &self.routes {
                let sample = self.streams[route.stream].sample(route.channel, self.position).unwrap_or(0.0);
                left += sample * route.left;
                right += sample * route.right;
            }
            frame[0] = (left * gain).clamp(-1.0, 1.0);
            frame[1] = (right * gain).clamp(-1.0, 1.0);
            self.position += 1;
        }
        self.meter(from, self.position);
        for buffer in &mut self.streams {
            buffer.drop_before(self.position);
        }
    }

    /// Raises each channel's meter to its peak over positions `from` to `to`, chosen or not,
    /// before volume and mute: the meter shows what the clip holds.
    fn meter(&self, from: u64, to: u64) {
        for (flat, &(stream, channel)) in self.layout.iter().enumerate() {
            let buffer = &self.streams[stream];
            let peak = (from..to).filter_map(|p| buffer.sample(channel, p)).fold(0.0f32, |m, s| m.max(s.abs()));
            self.meters.raise(flat, peak);
        }
    }

    /// Works out each heard channel's sides and gain from the choice.
    fn route(&mut self) {
        let mut chosen: Vec<usize> = match &self.choice.channels {
            None => (0..self.layout.len()).collect(),
            Some(list) => {
                list.iter().filter_map(|c| usize::try_from(c.0).ok()).filter(|&c| c < self.layout.len()).collect()
            }
        };
        chosen.sort_unstable();
        chosen.dedup();
        let sides: Vec<(bool, bool)> = match self.choice.map {
            ChannelMap::Mix => vec![(true, true); chosen.len()],
            ChannelMap::Lr if chosen.len() == 1 => vec![(true, true)],
            ChannelMap::Lr => (0..chosen.len()).map(|i| (i % 2 == 0, i % 2 == 1)).collect(),
        };
        let on_left = sides.iter().filter(|s| s.0).count();
        let on_right = sides.iter().filter(|s| s.1).count();
        let gain = |n: usize| if n == 0 { 0.0 } else { 1.0 / (n as f32).sqrt() };
        self.routes = chosen
            .iter()
            .zip(&sides)
            .map(|(&flat, &(l, r))| {
                let (stream, channel) = self.layout[flat];
                Route {
                    stream,
                    channel,
                    left: if l { gain(on_left) } else { 0.0 },
                    right: if r { gain(on_right) } else { 0.0 },
                }
            })
            .collect();
    }
}

/// The volume as the sample gain. The protocol's 0 to 2 loses nothing worth hearing in `f32`.
#[expect(clippy::cast_possible_truncation, reason = "a volume of 0 to 2 fits f32 to a millionth")]
fn volume_gain(volume: f64) -> f32 {
    volume as f32
}

#[cfg(test)]
mod tests;
