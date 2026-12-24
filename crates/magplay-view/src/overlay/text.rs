//! The overlay's text: the readout as lines, and the lines as a block of pixels (build plan
//! M3.6; the font chosen in S0.6). No GPU here, so every line is unit-tested.

use ab_glyph::{point, Font, FontVec, PxScale, ScaleFont};
use magplay_core::command::event::PlayState;
use magplay_core::command::Rate;
use magplay_core::player::readout::Readout;
use std::collections::HashMap;

/// Where Ubuntu's `fonts-dejavu-core` puts the font (PLAN §11, S0.6). A package dependency.
pub const FONT_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf";

/// The text's size in pixels for a window `height` pixels tall: a sixteenth of it, between
/// 9 (the smallest window, 160×90) and 32 (a 1080 screen is 32 already).
#[must_use]
pub fn px_of(height: u32) -> f32 {
    (height as f32 / 16.0).clamp(9.0, 32.0)
}

/// Below this window height (pixels) the overlay shows its few lines (PLAN §11: at 160×90
/// five lines covered most of the picture).
pub const FEW_LINES_UNDER: u32 = 180;

/// How many of the overlay's lines a window gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lines {
    /// Every line.
    All,
    /// A small window: the timecode (the frame when there is none) and the speed.
    Few,
}

impl Lines {
    /// The lines for a window `height` pixels tall.
    #[must_use]
    pub fn for_height(height: u32) -> Self {
        if height < FEW_LINES_UNDER {
            Self::Few
        } else {
            Self::All
        }
    }
}

/// The overlay's lines for a readout, top to bottom: timecode (when there is one), frame
/// and count, time, speed, title (when there is one); with `Lines::Few`, the timecode (the
/// frame when there is none) and the speed.
#[must_use]
pub fn lines_of(readout: &Readout, lines: Lines) -> Vec<String> {
    let mut out = Vec::with_capacity(5);
    let frame = format!("frame {} / {}", readout.frame.0, readout.frames);
    match (&readout.tc, lines) {
        (Some(tc), Lines::All) => {
            out.push(tc.clone());
            out.push(frame);
        }
        (Some(tc), Lines::Few) => out.push(tc.clone()),
        (None, _) => out.push(frame),
    }
    if lines == Lines::All {
        out.push(time_of(readout.seconds));
    }
    out.push(speed_of(readout.state, readout.rate).to_string());
    if let (Some(title), Lines::All) = (&readout.title, lines) {
        out.push(title.clone());
    }
    out
}

/// `H:MM:SS.ff`: hundredths of a second.
fn time_of(seconds: f64) -> String {
    let hundredths = hundredths_in(seconds);
    let (s, ff) = (hundredths / 100, hundredths % 100);
    format!("{}:{:02}:{:02}.{ff:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Whole hundredths of a second in `seconds`, rounded; 0 for a time before the start.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to 0 and rounded first")]
fn hundredths_in(seconds: f64) -> u64 {
    (seconds.max(0.0) * 100.0).round() as u64
}

/// Whole pixels in `v`, rounded up; 0 for a length below 0.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to 0 and rounded first")]
fn pixels(v: f32) -> u32 {
    v.max(0.0).ceil() as u32
}

/// `v` rounded to the nearest whole pixel, either way from the origin.
#[expect(clippy::cast_possible_truncation, reason = "rounded first; a glyph's offset is a few pixels")]
fn whole(v: f32) -> i32 {
    v.round() as i32
}

/// The speed line. §14 allowed: words on screen, not the protocol's state names.
fn speed_of(state: PlayState, rate: Rate) -> &'static str {
    match (state, rate) {
        (PlayState::Paused, _) => "paused", // §14 allowed: on screen
        (PlayState::Ended, _) => "end",
        (PlayState::Playing, Rate::Forward1) => "1×",
        (PlayState::Playing, Rate::Forward2) => "2×",
        (PlayState::Playing, Rate::Forward4) => "4×",
        (PlayState::Playing, Rate::Forward8) => "8×",
        (PlayState::Playing, Rate::Back1) => "-1×",
        (PlayState::Playing, Rate::Back2) => "-2×",
        (PlayState::Playing, Rate::Pause) => "paused", // §14 allowed: on screen
    }
}

/// A block of text as pixels: RGBA, premultiplied, white text on a translucent dark ground.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// `width × height × 4` bytes, rows top to bottom.
    pub rgba: Vec<u8>,
}

/// The ground's opacity, 0 to 1.
const GROUND: f32 = 0.6;
/// The space around the text, in text sizes.
const PADDING: f32 = 0.4;
/// Lines are this many text sizes apart.
const LEADING: f32 = 1.25;

/// One glyph drawn: where its pixels sit from the pen (left, baseline), and its coverage,
/// a byte a pixel.
struct Raster {
    left: i32,
    top: i32,
    width: u32,
    coverage: Vec<u8>,
    advance: f32,
}

/// Draws lines of text with one font, keeping each glyph it has drawn at each size. The
/// block is set anew for every frame while playing (its frame line changes), so this path
/// is integer work on bytes with nothing allocated but the block itself (a rounding a
/// pixel and an RGBA collected from an iterator here cost a third of a core).
pub struct Typesetter {
    font: FontVec,
    cache: HashMap<(u32, char), Raster>,
    /// The ground's and the text's alpha for each coverage byte.
    alpha: [u8; 256],
    /// The block's coverage, kept between blocks.
    scratch: Vec<u8>,
}

impl Typesetter {
    /// A typesetter for a TrueType font's bytes.
    ///
    /// # Errors
    ///
    /// The font's own, when the bytes are not a font.
    pub fn new(font: Vec<u8>) -> Result<Self, ab_glyph::InvalidFont> {
        let mut alpha = [0u8; 256];
        for (c, a) in alpha.iter_mut().enumerate() {
            *a = byte(GROUND + (1.0 - GROUND) * (c as f32 / 255.0));
        }
        Ok(Self { font: FontVec::try_from_vec(font)?, cache: HashMap::new(), alpha, scratch: Vec::new() })
    }

    /// The glyph for `c` at `px`, drawn once and kept. Tenths of a pixel of size are
    /// rounded away, so the cache stays small.
    fn raster(&mut self, px: f32, c: char) -> &Raster {
        let font = &self.font;
        self.cache.entry((pixels(px * 10.0), c)).or_insert_with(|| raster_of(font, px, c))
    }

    /// How much of `line` fits in `room` pixels at `px`: the characters, and their width.
    /// Stops at the first that does not fit, so a line of any length costs only the glyphs
    /// that are drawn.
    fn fitted(&mut self, px: f32, line: &str, room: f32) -> (usize, f32) {
        let (mut chars, mut width) = (0, 0.0);
        for c in line.chars() {
            let advance = self.raster(px, c).advance;
            if width + advance > room {
                break;
            }
            chars += c.len_utf8();
            width += advance;
        }
        (chars, width)
    }

    /// `lines` as a block at `px`, the text left-aligned, at most `max_width` pixels wide:
    /// a line that does not fit is cut where it stops fitting, so a title of any length
    /// gives a block the screen can hold. An empty block for no lines.
    pub fn block(&mut self, px: f32, lines: &[String], max_width: u32) -> Block {
        if lines.is_empty() {
            return Block { width: 0, height: 0, rgba: Vec::new() };
        }
        let padding = (px * PADDING).round();
        let leading = (px * LEADING).round();
        let ascent = self.font.as_scaled(PxScale::from(px)).ascent();
        let room = (max_width as f32 - 2.0 * padding).max(0.0);
        let fitted: Vec<(usize, f32)> = lines.iter().map(|l| self.fitted(px, l, room)).collect();
        let widest = fitted.iter().map(|f| f.1).fold(0.0, f32::max);
        let width = pixels(widest + 2.0 * padding).max(1);
        let height = pixels(leading * lines.len() as f32 + 2.0 * padding).max(1);
        let (w, h) = (index(width), index(height));
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.clear();
        scratch.resize(w * h, 0);
        for (row, (line, &(chars, _))) in lines.iter().zip(&fitted).enumerate() {
            let baseline = padding + leading * row as f32 + ascent;
            let mut pen = padding;
            for c in line[..chars].chars() {
                let raster = self.raster(px, c);
                let (x0, y0) = (whole(pen) + raster.left, whole(baseline) + raster.top);
                let gw = index(raster.width).max(1);
                // The glyph's columns inside the block, once per glyph; then whole rows.
                let (from, to) = (x0.max(0), (x0 + signed(gw)).min(signed(w)));
                if from < to {
                    for (gy, columns) in raster.coverage.chunks(gw).enumerate() {
                        let y = y0 + signed(gy);
                        if y < 0 || y >= signed(h) {
                            continue;
                        }
                        let dst = &mut scratch[index(y) * w + index(from)..index(y) * w + index(to)];
                        let src = &columns[index(from - x0)..index(to - x0)];
                        for (d, &s) in dst.iter_mut().zip(src) {
                            *d = (*d).max(s);
                        }
                    }
                }
                pen += raster.advance;
            }
        }
        let mut rgba = Vec::with_capacity(w * h * 4);
        for &c in &scratch {
            rgba.extend_from_slice(&[c, c, c, self.alpha[usize::from(c)]]);
        }
        self.scratch = scratch;
        Block { width, height, rgba }
    }
}

/// `c` drawn at `px` from the pen (left, baseline).
fn raster_of(font: &FontVec, px: f32, c: char) -> Raster {
    let scaled = font.as_scaled(PxScale::from(px));
    let id = scaled.glyph_id(c);
    let advance = scaled.h_advance(id);
    let glyph = id.with_scale_and_position(PxScale::from(px), point(0.0, 0.0));
    let Some(outlined) = scaled.outline_glyph(glyph) else {
        return Raster { left: 0, top: 0, width: 0, coverage: Vec::new(), advance };
    };
    let bounds = outlined.px_bounds();
    let (width, height) = (pixels(bounds.width()), pixels(bounds.height()));
    let mut coverage = vec![0; index(width * height)];
    outlined.draw(|x, y, c| {
        if let Some(p) = coverage.get_mut(index(y * width + x)) {
            *p = byte(c);
        }
    });
    Raster { left: whole(bounds.min.x), top: whole(bounds.min.y), width, coverage, advance }
}

/// `v`, 0 to 1, as a byte.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to 0..=1 first")]
fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A pixel count as an index.
fn index(v: impl TryInto<usize>) -> usize {
    v.try_into().unwrap_or(0)
}

/// A pixel count as a signed offset.
fn signed(v: usize) -> i32 {
    i32::try_from(v).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests;
