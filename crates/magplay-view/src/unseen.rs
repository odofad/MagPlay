//! Whether anybody can see the window. Wayland has no word for it that `winit` passes on,
//! but a compositor asks for no frames of a window it does not show (minimised, or on
//! another workspace), and a window inside another compositor's window is told no more than
//! that. So: frames were given to be drawn, and for [`UNSEEN_AFTER`] none was.

use std::time::{Duration, Instant};

/// How long frames wait undrawn before the window counts as unseen: longer than a desktop
/// stalls, and than the second some compositors leave between frames of a covered window.
pub const UNSEEN_AFTER: Duration = Duration::from_secs(2);

/// Whether the window counts as unseen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// Frames are drawn, or none has waited long.
    Yes,
    /// Frames have waited undrawn for [`UNSEEN_AFTER`].
    No,
}

/// Since when a frame has waited to be drawn.
#[derive(Debug, Default)]
pub struct Waiting {
    since: Option<Instant>,
}

impl Waiting {
    /// A frame was given to be drawn. `Seen::No` is said once, then the time starts again
    /// with the next frame.
    pub fn given(&mut self, now: Instant) -> Seen {
        let since = *self.since.get_or_insert(now);
        if now.duration_since(since) < UNSEEN_AFTER {
            return Seen::Yes;
        }
        self.since = None;
        Seen::No
    }

    /// The window was drawn.
    pub fn drawn(&mut self) {
        self.since = None;
    }

    /// Play began, stopped or changed its speed: the time counts from the next frame, not
    /// from one gone to at rest before it.
    pub fn rate_changed(&mut self) {
        self.since = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_undrawn_for_two_seconds_mean_unseen_said_once() {
        let start = Instant::now();
        let mut waiting = Waiting::default();
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(waiting.given(at(0)), Seen::Yes);
        assert_eq!(waiting.given(at(1999)), Seen::Yes);
        assert_eq!(waiting.given(at(2000)), Seen::No);
        assert_eq!(waiting.given(at(2040)), Seen::Yes);
        assert_eq!(waiting.given(at(4040)), Seen::No);
    }

    #[test]
    fn a_window_drawn_now_and_then_is_seen() {
        let start = Instant::now();
        let mut waiting = Waiting::default();
        for frame in 0..200 {
            let now = start + Duration::from_millis(40 * frame);
            assert_eq!(waiting.given(now), Seen::Yes, "frame {frame}");
            // One frame a second, as some compositors give a covered window.
            if frame % 25 == 0 {
                waiting.drawn();
            }
        }
    }

    #[test]
    fn play_after_a_frame_gone_to_at_rest_counts_from_the_play() {
        let start = Instant::now();
        let mut waiting = Waiting::default();
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(waiting.given(at(0)), Seen::Yes);
        waiting.rate_changed();
        assert_eq!(waiting.given(at(60_000)), Seen::Yes);
        assert_eq!(waiting.given(at(61_999)), Seen::Yes);
        assert_eq!(waiting.given(at(62_000)), Seen::No);
    }

    #[test]
    fn a_long_rest_between_drawn_frames_is_not_unseen() {
        let start = Instant::now();
        let mut waiting = Waiting::default();
        assert_eq!(waiting.given(start), Seen::Yes);
        waiting.drawn();
        assert_eq!(waiting.given(start + Duration::from_secs(60)), Seen::Yes);
    }
}
