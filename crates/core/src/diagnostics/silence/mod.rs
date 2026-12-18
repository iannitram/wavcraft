//! Silence scan and Delete Silence (B047).
//!
//! **Level measure: sample peak.** A frame is quiet when the largest absolute sample over the
//! scanned channels is below the threshold (`threshold_db` dBFS, full scale 1.0). A stretch is a
//! run of quiet frames at least `min_len_ms` long. (A short RMS window would ride over single
//! clicks; the peak never hides one, so audio is never cut that the scan could not see.)
//!
//! **Streamed.** The scan reads 64 K-frame chunks, one channel buffer each, and carries only the
//! start of the run it is in, so a stretch that crosses a chunk join is found whole. At most
//! [`MAX_STRETCHES`] are held; more is an error, not a truncated answer.
//!
//! **Delete Silence** shortens every stretch to `keep_ms` (half kept at each end of it) by deleting
//! its middle from all channels, as one history step labelled [`LABEL`]. The edits are pure
//! functions of one state to the next ([`crate::doc::edit`]), so the deletes are applied last to
//! first on a working state and only the final state is pushed: no compound history step is
//! needed, and Undo is the one old state. A document that is silent end to end is refused.
//! Markers are not on this base (a separate change), so none move.

mod delete;
mod scan;
mod types;

#[cfg(test)]
mod tests;

pub use delete::{Deleted, delete_silence, excess};
pub use scan::scan_silence;
pub use types::{LABEL, MAX_STRETCHES, SilenceError, SilenceParams, Stretch};
