//! MagPlay's player without a window: opening, decoding, the clocks, sound and commands.
//!
//! It runs headless and never depends on `magplay-view`, `winit` or `wgpu`.
#![warn(missing_docs)]

#[cfg(any(test, feature = "test-support"))]
pub mod blockcode;
pub mod clock;
pub mod command;
pub mod error;
#[cfg(any(test, feature = "test-support"))]
pub mod fixture;
pub mod log;
pub mod media;
pub mod player;
pub mod sound;
pub mod time;
