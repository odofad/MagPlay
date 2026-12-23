//! What the overlay shows (PLAN §2, item 7; build plan M3.6): the player's reading of where
//! playback is, for the window to draw. The window formats it; the player decides it.

use crate::command::event::PlayState;
use crate::command::Rate;
use crate::time::FrameNumber;

/// Whether the overlay is drawn. On at the start; the host's `overlay` and `Shift+O` turn it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    /// Drawn.
    Shown,
    /// Not drawn: picture only.
    Hidden,
}

impl Overlay {
    /// The opposite.
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Shown => Self::Hidden,
            Self::Hidden => Self::Shown,
        }
    }
}

/// Where playback is, for the overlay: everything on it but the meters, which the window
/// draws from the sound thread's own figures.
#[derive(Debug, Clone, PartialEq)]
pub struct Readout {
    /// The frame's timecode, when the clip has one.
    pub tc: Option<String>,
    /// The frame showing.
    pub frame: FrameNumber,
    /// How many frames the clip has.
    pub frames: u64,
    /// The frame's time from the clip's start, in seconds.
    pub seconds: f64,
    /// Playing, paused or ended.
    pub state: PlayState,
    /// The shuttle rate while playing.
    pub rate: Rate,
    /// The host's title for the clip, when it gave one.
    pub title: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overlay_toggles() {
        assert_eq!(Overlay::Shown.toggled(), Overlay::Hidden);
        assert_eq!(Overlay::Hidden.toggled(), Overlay::Shown);
        assert_eq!(Overlay::Shown.toggled().toggled(), Overlay::Shown);
    }
}
