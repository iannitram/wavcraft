//! The word-timed transcript of a document (v1 section L, roadmap L1, #1057).
//!
//! A [`Transcript`] is the words in order, each with its start and end **frame** at the
//! document's sample rate (end exclusive). Words never overlap: each starts at or after the
//! previous one's end. It is written as JSON ([`Transcript::to_json`]) and read back strictly
//! ([`Transcript::from_json`]): an unknown version, a missing field, a number that is not a
//! whole frame, an empty or backwards word or an overlap is an error, never a guess.
//!
//! The transcript is kept beside the audio file as `<file name>.transcript.json`
//! ([`sidecar_path`], [`save_beside`], [`load_beside`]).

pub mod align;
mod edit;
pub mod export;
pub mod filler;
mod io;
mod json;
pub mod mel;
pub mod models;
mod run;
pub mod search;
mod shift;
mod types;
pub mod windows;

pub use edit::{delete_fillers, delete_fillers_and_ranges, delete_ranges, delete_ranges_quiet, delete_words, delete_words_quiet};
pub use io::{MAX_SIDECAR_BYTES, load_beside, save_beside, sidecar_path};
pub use run::{FakeEngine, SpeechEngine, transcribe};
#[cfg(feature = "whisper")]
pub use run::{WhisperEngine, map_asr_words};
pub use shift::{fold_shifts, lane_boxes};
pub use types::{Transcript, VERSION, Word};
