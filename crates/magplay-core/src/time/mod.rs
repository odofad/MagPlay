//! Frame numbers and time, in exact integer arithmetic (coding rulebook §16).
//!
//! A frame is identified by its presentation time ([`Pts`]) in its stream's [`TimeBase`].
//! [`Timeline`] turns a frame number into that time and back, from the first frame's time
//! and the [`FrameRate`], with no floating point and no counting of packets.
//!
//! Streams store each frame's time rounded to their time base: at 29.97 fps in a 1/1000
//! time base, frame 1 is stamped 33, not 33.37. So there are two ways back from a time to a
//! frame, and each names its rounding:
//!
//! - [`Timeline::frame_nearest`] finds a frame by its own time stamp (nearest);
//! - [`Timeline::frame_showing_at`] finds the frame on screen at a moment: the last frame
//!   whose time stamp is at or before it (down).
//!
//! `f64` seconds appear only at the edge, for people and the protocol
//! ([`Timeline::seconds_of`], [`Timeline::frame_at_seconds`]).

pub mod timecode;

use crate::error::{Error, ErrorCode};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use std::time::Duration;

/// Greatest common divisor, for keeping rationals reduced.
fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `n / d` rounded to the nearest integer, halves away from zero. `d` is positive.
fn div_nearest(n: i128, d: i128) -> i128 {
    if n >= 0 {
        (n + d / 2) / d
    } else {
        -((-n + d / 2) / d)
    }
}

/// `n / d` rounded down (towards minus infinity). `d` is positive.
fn div_down(n: i128, d: i128) -> i128 {
    n.div_euclid(d)
}

/// A positive rational `num / den`, reduced. The shared shape of [`TimeBase`] and [`FrameRate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Ratio {
    num: u32,
    den: u32,
}

impl Ratio {
    fn new(num: u32, den: u32) -> Option<Self> {
        if num == 0 || den == 0 {
            return None;
        }
        let g = gcd(u64::from(num), u64::from(den));
        // Dividing by a common divisor never makes a u32 larger, so both still fit.
        let num = u32::try_from(u64::from(num) / g).ok()?;
        let den = u32::try_from(u64::from(den) / g).ok()?;
        Some(Self { num, den })
    }
}

/// The unit a stream counts its time in, such as `1/90000` of a second. Always positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeBase(Ratio);

impl TimeBase {
    /// A time base of `num / den` seconds per tick, reduced; `None` if either is zero.
    #[must_use]
    pub fn new(num: u32, den: u32) -> Option<Self> {
        Ratio::new(num, den).map(Self)
    }

    /// Seconds per tick: the numerator.
    #[must_use]
    pub fn num(self) -> u32 {
        self.0.num
    }

    /// Seconds per tick: the denominator.
    #[must_use]
    pub fn den(self) -> u32 {
        self.0.den
    }
}

impl fmt::Display for TimeBase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.0.num, self.0.den)
    }
}

/// Frames per second as an exact rational, such as `30000/1001` for 29.97. Always positive.
///
/// In the protocol it is the rational string (`"30000/1001"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct FrameRate(Ratio);

impl FrameRate {
    /// A rate of `num / den` frames per second, reduced; `None` if either is zero.
    #[must_use]
    pub fn new(num: u32, den: u32) -> Option<Self> {
        Ratio::new(num, den).map(Self)
    }

    /// Frames per second: the numerator.
    #[must_use]
    pub fn num(self) -> u32 {
        self.0.num
    }

    /// Frames per second: the denominator.
    #[must_use]
    pub fn den(self) -> u32 {
        self.0.den
    }
}

/// Written as the protocol's rational string: `30000/1001`, `25/1`.
impl fmt::Display for FrameRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.0.num, self.0.den)
    }
}

/// Reads the protocol's rational string, `num/den`; a bare integer means `num/1`.
impl FromStr for FrameRate {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        let bad = || Error::new(ErrorCode::BadValue, format!("not a frame rate: {text:?}"));
        let (num, den) = text.split_once('/').unwrap_or((text, "1"));
        let num = num.trim().parse().map_err(|_| bad())?;
        let den = den.trim().parse().map_err(|_| bad())?;
        Self::new(num, den).ok_or_else(bad)
    }
}

impl From<FrameRate> for String {
    fn from(rate: FrameRate) -> Self {
        rate.to_string()
    }
}

impl TryFrom<String> for FrameRate {
    type Error = Error;

    fn try_from(text: String) -> Result<Self, Error> {
        text.parse()
    }
}

/// A presentation time stamp: a time in a stream's [`TimeBase`]. May be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pts(pub i64);

/// A frame's place in the clip, counting from 0 at the first video frame.
///
/// In the protocol it is a plain integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FrameNumber(pub u64);

/// How a stream's frames sit in time: where frame 0 starts, the rate, and the time base.
///
/// Frame `n` is at `start + n / rate`, converted to the time base and rounded to the
/// nearest tick, as an encoder stamps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeline {
    start: Pts,
    rate: FrameRate,
    time_base: TimeBase,
}

impl Timeline {
    /// The timeline of a stream whose frame 0 is at `start`.
    #[must_use]
    pub fn new(start: Pts, rate: FrameRate, time_base: TimeBase) -> Self {
        Self { start, rate, time_base }
    }

    /// The frame rate.
    #[must_use]
    pub fn rate(&self) -> FrameRate {
        self.rate
    }

    /// The time base.
    #[must_use]
    pub fn time_base(&self) -> TimeBase {
        self.time_base
    }

    /// Ticks from frame 0 to frame `n` are `n * ticks_num / ticks_den` (not yet rounded).
    fn ticks_per_frame(&self) -> (i128, i128) {
        let r = self.rate.0;
        let t = self.time_base.0;
        (i128::from(r.den) * i128::from(t.den), i128::from(r.num) * i128::from(t.num))
    }

    /// The time stamp of frame `n`, rounded to the nearest tick. `None` only if it would not
    /// fit in an `i64`, which no real clip reaches.
    #[must_use]
    pub fn pts_of(&self, frame: FrameNumber) -> Option<Pts> {
        let (num, den) = self.ticks_per_frame();
        // Rounding: nearest, as encoders stamp frames.
        let offset = div_nearest(i128::from(frame.0) * num, den);
        i64::try_from(i128::from(self.start.0) + offset).ok().map(Pts)
    }

    /// The frame whose own time stamp is nearest to `pts`; `None` before frame 0 by more than
    /// half a frame, or past what a frame number can hold.
    ///
    /// For identifying a decoded frame by its time stamp. Every `pts_of(n)` gives back `n`.
    #[must_use]
    pub fn frame_nearest(&self, pts: Pts) -> Option<FrameNumber> {
        let (num, den) = self.ticks_per_frame();
        let ticks = i128::from(pts.0) - i128::from(self.start.0);
        // Rounding: nearest frame.
        let n = div_nearest(ticks * den, num);
        u64::try_from(n).ok().map(FrameNumber)
    }

    /// The frame on screen at `pts`: the last frame whose time stamp is at or before it.
    /// `None` before frame 0, or past what a frame number can hold.
    ///
    /// For deciding which frame is due at a clock's time.
    #[must_use]
    pub fn frame_showing_at(&self, pts: Pts) -> Option<FrameNumber> {
        let (num, den) = self.ticks_per_frame();
        let ticks = i128::from(pts.0) - i128::from(self.start.0);
        // Rounding: down, then corrected by one either way, because frames' stamps are
        // rounded to the nearest tick and may sit just before or after their exact time.
        let guess = div_down(ticks * den, num);
        let stamp = |n: i128| i128::from(self.start.0) + div_nearest(n * num, den);
        let at = i128::from(pts.0);
        let n = if stamp(guess + 1) <= at {
            guess + 1
        } else if stamp(guess) > at {
            guess - 1
        } else {
            guess
        };
        u64::try_from(n).ok().map(FrameNumber)
    }

    /// The time stamp `elapsed` after `from`, for turning a clock's time into stream time.
    /// `None` only if it would not fit in an `i64`.
    ///
    /// Rounding: down, so a time stamp is never reached before its moment.
    #[must_use]
    pub fn pts_after(&self, from: Pts, elapsed: Duration) -> Option<Pts> {
        let t = self.time_base.0;
        let ticks =
            div_down(i128::try_from(elapsed.as_nanos()).ok()? * i128::from(t.den), i128::from(t.num) * 1_000_000_000);
        i64::try_from(i128::from(from.0) + ticks).ok().map(Pts)
    }

    /// Seconds from frame 0 to frame `n`, for people and the protocol only.
    #[must_use]
    pub fn seconds_of(&self, frame: FrameNumber) -> f64 {
        // The edge of the integer world (rulebook §16): exact enough for display.
        frame.0 as f64 * f64::from(self.rate.0.den) / f64::from(self.rate.0.num)
    }

    /// The frame on screen `seconds` after frame 0, as a host asks for it (`seek` by
    /// `seconds`). `None` for a negative, infinite or not-a-number value.
    ///
    /// Rounding: down, with a tolerance of a millionth of a frame, so that a time this
    /// timeline wrote for a frame (`seconds_of`) reads back as that frame.
    #[must_use]
    pub fn frame_at_seconds(&self, seconds: f64) -> Option<FrameNumber> {
        if !seconds.is_finite() || seconds < 0.0 {
            return None;
        }
        let frames = seconds * f64::from(self.rate.0.num) / f64::from(self.rate.0.den);
        let down = (frames + 1e-6).floor();
        // A frame number holds any time a clip can have; past that there is no frame.
        if down >= 1.8e19 {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "checked above: finite, not negative, and below u64::MAX"
        )]
        let n = down as u64;
        Some(FrameNumber(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(num: u32, den: u32) -> FrameRate {
        FrameRate::new(num, den).expect("a non-zero rate")
    }

    fn tb(num: u32, den: u32) -> TimeBase {
        TimeBase::new(num, den).expect("a non-zero time base")
    }

    /// The rates PLAN §5's fixtures use.
    fn rates() -> [FrameRate; 5] {
        [rate(24000, 1001), rate(25, 1), rate(30000, 1001), rate(50, 1), rate(60000, 1001)]
    }

    /// Time bases real files use, some unrelated to the rate.
    fn time_bases(r: FrameRate) -> Vec<TimeBase> {
        vec![tb(1, 90000), tb(1, 1000), tb(1, 12800), tb(r.den(), r.num())]
    }

    fn starts() -> [Pts; 4] {
        [Pts(0), Pts(1001), Pts(-2002), Pts(3600 * 90000)]
    }

    #[test]
    fn rationals_are_reduced_and_zero_is_refused() {
        assert_eq!(rate(60000, 2002), rate(30000, 1001));
        assert_eq!(rate(50, 2).to_string(), "25/1");
        assert_eq!(tb(1001, 30000).to_string(), "1001/30000");
        assert_eq!(FrameRate::new(0, 1), None);
        assert_eq!(FrameRate::new(25, 0), None);
        assert_eq!(TimeBase::new(0, 90000), None);
    }

    #[test]
    fn a_rate_reads_and_writes_as_the_protocols_string() {
        assert_eq!("30000/1001".parse::<FrameRate>().expect("parses"), rate(30000, 1001));
        assert_eq!("25".parse::<FrameRate>().expect("parses"), rate(25, 1));
        assert_eq!(" 60000 / 2002 ".parse::<FrameRate>().expect("parses"), rate(30000, 1001));
        for bad in ["", "0/1", "25/0", "29.97", "x/1", "-25/1", "1/2/3"] {
            let e = bad.parse::<FrameRate>().expect_err(bad);
            assert_eq!(e.code(), ErrorCode::BadValue, "{bad:?}");
        }
        let json = serde_json::to_string(&rate(24000, 1001)).expect("serialises");
        assert_eq!(json, "\"24000/1001\"");
        assert_eq!(serde_json::from_str::<FrameRate>(&json).expect("parses"), rate(24000, 1001));
        assert_eq!(serde_json::to_string(&FrameNumber(42)).expect("serialises"), "42");
    }

    #[test]
    fn frame_0_is_at_the_start() {
        for r in rates() {
            for t in time_bases(r) {
                for s in starts() {
                    let line = Timeline::new(s, r, t);
                    assert_eq!(line.pts_of(FrameNumber(0)), Some(s), "{r} in {t} from {s:?}");
                    assert_eq!(line.frame_nearest(s), Some(FrameNumber(0)));
                    assert_eq!(line.frame_showing_at(s), Some(FrameNumber(0)));
                }
            }
        }
    }

    #[test]
    fn every_frame_reads_back_from_its_own_stamp() {
        for r in rates() {
            for t in time_bases(r) {
                for s in starts() {
                    let line = Timeline::new(s, r, t);
                    for n in (0..3000).chain(2_000_000..2_000_100) {
                        let pts = line.pts_of(FrameNumber(n)).expect("fits");
                        let msg = format!("frame {n} at {r} in {t} from {s:?}, stamped {pts:?}");
                        assert_eq!(line.frame_nearest(pts), Some(FrameNumber(n)), "nearest: {msg}");
                        assert_eq!(line.frame_showing_at(pts), Some(FrameNumber(n)), "showing: {msg}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_frame_showing_stays_until_the_next_frame_is_stamped() {
        // 29.97 in 1/1000: frame 1 is stamped 33 (exact 33.37), frame 2 at 67 (66.73).
        let line = Timeline::new(Pts(0), rate(30000, 1001), tb(1, 1000));
        assert_eq!(line.pts_of(FrameNumber(1)), Some(Pts(33)));
        assert_eq!(line.pts_of(FrameNumber(2)), Some(Pts(67)));
        assert_eq!(line.frame_showing_at(Pts(32)), Some(FrameNumber(0)));
        assert_eq!(line.frame_showing_at(Pts(33)), Some(FrameNumber(1)));
        assert_eq!(line.frame_showing_at(Pts(66)), Some(FrameNumber(1)));
        assert_eq!(line.frame_showing_at(Pts(67)), Some(FrameNumber(2)));
        // Nearest goes by the closer stamp instead.
        assert_eq!(line.frame_nearest(Pts(50)), Some(FrameNumber(1)));
        assert_eq!(line.frame_nearest(Pts(51)), Some(FrameNumber(2)));
    }

    #[test]
    fn exact_rates_in_their_own_time_base_need_no_rounding() {
        let line = Timeline::new(Pts(0), rate(30000, 1001), tb(1001, 30000));
        assert_eq!(line.pts_of(FrameNumber(107_892)), Some(Pts(107_892)));
        let line = Timeline::new(Pts(0), rate(25, 1), tb(1, 90000));
        assert_eq!(line.pts_of(FrameNumber(25)), Some(Pts(90000)));
        assert_eq!(line.pts_of(FrameNumber(1)), Some(Pts(3600)));
    }

    #[test]
    fn a_day_at_59_94_drifts_no_frame() {
        // 24 hours of 59.94 is 5_178_816 frames; the last one's stamp must still read back.
        let line = Timeline::new(Pts(0), rate(60000, 1001), tb(1, 90000));
        let last = FrameNumber(5_178_815);
        let pts = line.pts_of(last).expect("fits");
        assert_eq!(pts, Pts(7_775_990_723), "1501.5 ticks a frame; the half rounds up");
        assert_eq!(line.frame_nearest(pts), Some(last));
        assert_eq!(line.frame_showing_at(pts), Some(last));
    }

    #[test]
    fn times_before_frame_0_have_no_frame() {
        let line = Timeline::new(Pts(1001), rate(25, 1), tb(1, 1000));
        assert_eq!(line.frame_showing_at(Pts(1000)), None);
        assert_eq!(line.frame_showing_at(Pts(-5)), None);
        assert_eq!(line.frame_nearest(Pts(1001 - 21)), None, "more than half a frame before");
        assert_eq!(line.frame_nearest(Pts(1001 - 19)), Some(FrameNumber(0)), "less than half");
    }

    #[test]
    fn seconds_go_out_and_come_back_as_the_same_frame() {
        for r in rates() {
            let line = Timeline::new(Pts(0), r, tb(1, 90000));
            for n in (0..5000).chain([86_399 * 60, 5_178_815]) {
                let s = line.seconds_of(FrameNumber(n));
                assert_eq!(line.frame_at_seconds(s), Some(FrameNumber(n)), "frame {n} at {r}: {s} s");
            }
        }
    }

    #[test]
    fn a_second_lands_on_the_frame_showing_then() {
        let line = Timeline::new(Pts(0), rate(30000, 1001), tb(1, 90000));
        // At 29.97, frame 29 starts at 0.968 s and frame 30 at 1.001 s.
        assert_eq!(line.frame_at_seconds(1.0), Some(FrameNumber(29)));
        assert_eq!(line.frame_at_seconds(1.001_001_001_1), Some(FrameNumber(30)));
        let line = Timeline::new(Pts(0), rate(25, 1), tb(1, 1000));
        assert_eq!(line.frame_at_seconds(2.0), Some(FrameNumber(50)));
        assert!((line.seconds_of(FrameNumber(50)) - 2.0).abs() < 1e-12, "25 fps is exact");
    }

    #[test]
    fn clock_time_becomes_stream_time_rounded_down() {
        let line = Timeline::new(Pts(500), rate(25, 1), tb(1, 90000));
        assert_eq!(line.pts_after(Pts(500), Duration::from_secs(1)), Some(Pts(90_500)));
        assert_eq!(line.pts_after(Pts(500), Duration::from_nanos(11_111)), Some(Pts(500)), "0.99 tick");
        assert_eq!(line.pts_after(Pts(500), Duration::from_nanos(11_112)), Some(Pts(501)));
        // At 29.97 in 1/1000: frame 30 is stamped 1001, so it shows from 1.001 s on, not before.
        let line = Timeline::new(Pts(0), rate(30000, 1001), tb(1, 1000));
        let at = |ms| line.frame_showing_at(line.pts_after(Pts(0), Duration::from_millis(ms)).expect("fits"));
        assert_eq!(at(1000), Some(FrameNumber(29)));
        assert_eq!(at(1001), Some(FrameNumber(30)));
    }

    #[test]
    fn bad_seconds_have_no_frame() {
        let line = Timeline::new(Pts(0), rate(25, 1), tb(1, 1000));
        assert_eq!(line.frame_at_seconds(-0.04), None);
        assert_eq!(line.frame_at_seconds(f64::NAN), None);
        assert_eq!(line.frame_at_seconds(f64::INFINITY), None);
        assert_eq!(line.frame_at_seconds(1e30), None);
    }
}
