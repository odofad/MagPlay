//! MagPlay's player without a window: opening, decoding, the clocks, sound and commands.
//!
//! It runs headless and never depends on `magplay-view`, `winit` or `wgpu`.
#![warn(missing_docs)]

pub mod blockcode;
pub mod clock;
pub mod command;
pub mod error;
pub mod fixture;
pub mod log;
pub mod media;
pub mod player;
pub mod sound;
pub mod time;
