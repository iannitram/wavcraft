//! The Effects Rack (f31): an ordered list of effect slots, each with a power switch, plus input
//! gain, output gain and a dry/wet Mix for the whole rack.
//!
//! [`RackConfig`] is plain data (what the panel edits, what a rack preset stores). A
//! [`RackProcessor`] is built from it with all its memory allocated, then run block by block with
//! no allocation and no locks, so the player can use it in the audio callback; [`apply`] runs the
//! same processor over a range of a document as one undoable edit named "Effects Rack".

mod apply;
mod config;
mod processor;
#[cfg(test)]
mod tests;

pub use apply::{LABEL, apply, apply_with_tail};
pub use config::{DEFAULT_SLOTS, GAIN_DB, RackConfig, SlotConfig};
pub use processor::{MAX_BLOCK, MAX_CHANNELS, RackProcessor};
