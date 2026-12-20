//! The filler finder (L4.1, #1060): which words of a [`super::Transcript`] are fillers such as "um"
//! or "uh". Case and punctuation are ignored, and only whole words match ("umbrella" is not "um").
//! A stretched filler ("umm", "uhhh") matches its short form, and [`repeats`] finds a word said
//! twice in a row ("the the").

mod detect;
mod pauses;

pub use detect::{DEFAULT_FILLERS, fillers, repeats};
pub use pauses::{default_pause_frames, pauses, plan_shortens, shorten_cut};

#[cfg(test)]
mod tests;
