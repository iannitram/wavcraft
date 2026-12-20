//! The multitrack time ruler as a pure model (row C083): given a visible time range in seconds, the
//! pixel width available and the least room one label needs, pick a "nice" tick step and list the
//! ticks (time, major or minor, label). No drawing and no UI types live here.
//!
//! Two label formats: decimal seconds (`12s`, `0.25s`) and minutes:seconds (`1:05`, `1:00:00`,
//! with `.mmm` milliseconds only when the step is under one second). Steps come from fixed tables.
//! A tick is major when it lies on the next coarser step in the table (the last step has none, so
//! all its ticks are major). A range that would need more than [`MAX_TICKS`] ticks is refused, so a
//! huge range cannot allocate without bound; times above [`MAX_SECONDS`] are refused too.

mod format;
mod steps;
mod ticks;
mod types;

pub use format::format_label;
pub use steps::nice_step;
pub use ticks::{ruler_ticks, validate_ruler_input};
pub use types::{MAX_SECONDS, MAX_TICKS, Ruler, RulerError, RulerFormat, Tick};
