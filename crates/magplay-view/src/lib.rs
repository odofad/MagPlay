//! MagPlay's window and drawing.
//!
//! It draws the frame it is given and reports input. It never decodes or keeps playback state.
#![warn(missing_docs)]

pub mod adapter;
pub mod colour;
pub mod keynames;
pub mod keys;
pub mod meters;
pub mod overlay;
pub mod picture;
pub mod state;
pub mod unseen;
pub mod window;
