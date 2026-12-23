//! Timecode, drop-frame included (build plan M3.5; coding rulebook §16).
//!
//! `HH:MM:SS:FF`, or `HH:MM:SS;FF` for drop-frame. Timecode counts frames at the nominal
//! rate (24, 25, 30, 50, 60 a second) and wraps at 24 hours. Drop-frame timecode, at 29.97
//! and 59.94 only, skips frame labels `00` and `01` (`00` to `03` at 59.94) at the start of
//! every minute except every tenth, so the labels keep up with the clock. All the maths is
//! on whole frame counts (SMPTE 12M); seconds come in only at the edge.

use crate::error::{Error, ErrorCode};
use crate::time::FrameRate;
use std::fmt;

/// Whether labels are dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropFrame {
    /// `HH:MM:SS;FF`: at 29.97 and 59.94.
    Yes,
    /// `HH:MM:SS:FF`.
    No,
}

/// How timecode counts for one clip: the nominal rate and whether labels are dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodeBase {
    /// Whole frames a second: 24 at 23.976, 30 at 29.97, 60 at 59.94.
    pub nominal: u32,
    /// Drop-frame or not.
    pub drop: DropFrame,
}

impl TimecodeBase {
    /// The base for a clip's rate, dropping labels if asked: `bad_value` when drop-frame is
    /// asked at a rate that has none (only 29.97 and 59.94 have), or the rate has no
    /// timecode (under 1 a second, or over 240).
    ///
    /// # Errors
    ///
    /// `bad_value`, as above.
    pub fn for_rate(rate: FrameRate, drop: DropFrame) -> Result<Self, Error> {
        let (num, den) = (u64::from(rate.num()), u64::from(rate.den()));
        let nominal = u32::try_from((num + den / 2) / den).unwrap_or(u32::MAX);
        if !(1..=240).contains(&nominal) {
            return Err(Error::new(ErrorCode::BadValue, format!("no timecode at {rate}")));
        }
        let fractional = den != 1 && num % den != 0;
        if drop == DropFrame::Yes && !(fractional && (nominal == 30 || nominal == 60)) {
            return Err(Error::new(
                ErrorCode::BadValue,
                format!("drop-frame timecode is for 29.97 and 59.94, not {rate}"),
            ));
        }
        Ok(Self { nominal, drop })
    }

    /// How many labels are dropped at the start of a minute: 2 at 30, 4 at 60.
    fn dropped_per_minute(self) -> u64 {
        match self.drop {
            DropFrame::Yes => u64::from(self.nominal) / 15,
            DropFrame::No => 0,
        }
    }

    /// Frames in a day of this timecode: where the count wraps.
    fn frames_in_a_day(self) -> u64 {
        let nominal = u64::from(self.nominal);
        // 24 hours of minutes, less the dropped labels of 54 minutes an hour.
        24 * 60 * 60 * nominal - 24 * 54 * self.dropped_per_minute()
    }

    /// The timecode of frame `count` from `00:00:00:00`, wrapping at 24 hours.
    #[must_use]
    pub fn timecode_of(self, count: u64) -> Timecode {
        let nominal = u64::from(self.nominal);
        let count = count % self.frames_in_a_day();
        let dropped = self.dropped_per_minute();
        // Add back the dropped labels: with drop-frame, a ten-minute block has 10 minutes
        // of labels less 9 drops, and each later minute of the block less one drop.
        let labels = if dropped == 0 {
            count
        } else {
            let per_minute = 60 * nominal;
            let per_ten = 10 * per_minute - 9 * dropped;
            let (tens, rest) = (count / per_ten, count % per_ten);
            // The first minute of the block drops nothing; after it, each minute does.
            let later_minutes = rest.saturating_sub(dropped).checked_div(per_minute - dropped).unwrap_or(0);
            count + dropped * (9 * tens + later_minutes)
        };
        let frames = labels % nominal;
        let seconds = labels / nominal;
        Timecode {
            hours: u8::try_from(seconds / 3600 % 24).unwrap_or(0),
            minutes: u8::try_from(seconds / 60 % 60).unwrap_or(0),
            seconds: u8::try_from(seconds % 60).unwrap_or(0),
            frames: u8::try_from(frames).unwrap_or(0),
            drop: self.drop,
        }
    }

    /// The frame count of `tc` from `00:00:00:00`.
    ///
    /// # Errors
    ///
    /// `bad_value` when `tc` does not exist in this base: a frame label past the rate, a
    /// dropped label, or a drop mark that does not match.
    pub fn count_of(self, tc: Timecode) -> Result<u64, Error> {
        let bad = |why: &str| Error::new(ErrorCode::BadValue, format!("{tc} {why}"));
        if tc.drop != self.drop {
            return Err(bad(match self.drop {
                DropFrame::Yes => "is not drop-frame, but this clip's timecode is (use ;)",
                DropFrame::No => "is drop-frame, but this clip's timecode is not (use :)",
            }));
        }
        let nominal = u64::from(self.nominal);
        if u64::from(tc.frames) >= nominal {
            return Err(bad("has a frame past the rate"));
        }
        let dropped = self.dropped_per_minute();
        if dropped > 0 && tc.seconds == 0 && !tc.minutes.is_multiple_of(10) && u64::from(tc.frames) < dropped {
            return Err(bad("is a dropped label"));
        }
        let minutes = u64::from(tc.hours) * 60 + u64::from(tc.minutes);
        let labels = (minutes * 60 + u64::from(tc.seconds)) * nominal + u64::from(tc.frames);
        Ok(labels - dropped * (minutes - minutes / 10))
    }
}

/// A timecode as read or shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timecode {
    /// 0 to 23.
    pub hours: u8,
    /// 0 to 59.
    pub minutes: u8,
    /// 0 to 59.
    pub seconds: u8,
    /// 0 to the nominal rate less one.
    pub frames: u8,
    /// Whether it is written with `;`.
    pub drop: DropFrame,
}

impl std::str::FromStr for Timecode {
    type Err = Error;

    /// `HH:MM:SS:FF` or `HH:MM:SS;FF`; the hours, minutes and seconds in range.
    fn from_str(text: &str) -> Result<Self, Error> {
        let bad =
            || Error::new(ErrorCode::BadValue, format!("not a timecode: {text:?} (HH:MM:SS:FF, or ; for drop-frame)"));
        let (clock, frames, drop) = match text.rsplit_once([':', ';']) {
            Some((clock, frames)) if text.as_bytes().get(clock.len()) == Some(&b';') => (clock, frames, DropFrame::Yes),
            Some((clock, frames)) => (clock, frames, DropFrame::No),
            None => return Err(bad()),
        };
        let mut parts = clock.split(':');
        let mut field = |limit: u8| -> Result<u8, Error> {
            let part = parts.next().ok_or_else(bad)?;
            if part.len() != 2 {
                return Err(bad());
            }
            let value: u8 = part.parse().map_err(|_| bad())?;
            if value >= limit {
                Err(bad())
            } else {
                Ok(value)
            }
        };
        let (hours, minutes, seconds) = (field(24)?, field(60)?, field(60)?);
        if parts.next().is_some() || frames.len() != 2 {
            return Err(bad());
        }
        let frames = frames.parse().map_err(|_| bad())?;
        Ok(Self { hours, minutes, seconds, frames, drop })
    }
}

impl fmt::Display for Timecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mark = match self.drop {
            DropFrame::Yes => ';',
            DropFrame::No => ':',
        };
        write!(f, "{:02}:{:02}:{:02}{mark}{:02}", self.hours, self.minutes, self.seconds, self.frames)
    }
}

/// A clip's timecode: frame 0's timecode and the base it counts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipTimecode {
    base: TimecodeBase,
    /// Frame 0's count in the base.
    start: u64,
}

impl ClipTimecode {
    /// A clip whose frame 0 is `start`, at `rate`; drop-frame as `start` is written.
    ///
    /// # Errors
    ///
    /// `bad_value` when `start` does not exist at `rate`.
    pub fn new(start: Timecode, rate: FrameRate) -> Result<Self, Error> {
        let base = TimecodeBase::for_rate(rate, start.drop)?;
        Ok(Self { base, start: base.count_of(start)? })
    }

    /// The timecode of frame `frame` (wrapping at midnight).
    #[must_use]
    pub fn of_frame(self, frame: u64) -> Timecode {
        self.base.timecode_of(self.start.wrapping_add(frame))
    }

    /// The frame with timecode `tc`, counted from the start; the day after the start if
    /// `tc` is before it (a clip across midnight).
    ///
    /// # Errors
    ///
    /// `bad_value` when `tc` does not exist in this clip's base.
    pub fn frame_of(self, tc: Timecode) -> Result<u64, Error> {
        let count = self.base.count_of(tc)?;
        Ok(if count >= self.start { count - self.start } else { count + self.base.frames_in_a_day() - self.start })
    }
}

#[cfg(test)]
mod tests;
