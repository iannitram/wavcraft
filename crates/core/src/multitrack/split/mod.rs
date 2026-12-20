//! Split a stereo track into two mono tracks (C111). The multitrack model has no undo, so this edit has none either.
//!
//! Rules (tested in `crates/core/tests/split_to_mono.rs`):
//! - Only a stereo audio track with two-channel clip audio can be split; otherwise an [`super::MtError`] is returned unchanged.
//! - New tracks are named "<name> L" and "<name> R" within `MAX_NAME_CHARS` and take the stereo track's place.
//! - Properties are copied to both tracks except ids, names, mono format, hard-panned pair (-1.0 / +1.0), and record/monitor off.
//! - Each audio clip gets left/right mono sources shared per old source; unused old sources are dropped with their audio.

mod names;
mod pair;
mod sources;

pub use names::split_name;

#[cfg(test)]
mod tests;
