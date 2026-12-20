//! DeClicker and Automatic Click Remover (B046, B072): find short impulses (clicks, pops) in
//! spoken-word and vinyl transfers and redraw each one from the audio around it.
//!
//! **Detector.** For every channel the second difference `e[n] = x[n-1] - 2x[n] + x[n+1]` is
//! taken; it is small for music and speech (smooth) and large for an impulse. The noise level
//! of `e` is a robust running scale (the median of `|e|` over each [`WINDOW`] centres, divided
//! by 0.6745, so a click inside the window does not move it). A centre is *high* when `|e|` is
//! over `k_high` times that scale and *low* when over a third of it; `k_high` follows the
//! sensitivity (8 at 1 %, about 5 at the default 50 %, about 2 at 100 %). A click is a run of
//! low centres (gaps of up to [`GAP`] frames allowed) that holds at least one high centre; the
//! reported [`Region`](super::Region) spans the run. A run longer than `max_width_ms` is not a
//! click (it is a loud passage) and is dropped. The first difference is judged the same way,
//! which catches the two edges of a flat-topped pulse (no second difference inside it); two such
//! edges of opposite sign, with a plateau between them off the surrounding level, are merged into
//! one click. Both kinds of residual must also clear a fixed floor of about -80 dBFS, so
//! near-silence is left alone. The scan reads 64 K frames at a time and carries the state across
//! chunk joins, so a click that straddles one is found whole.
//!
//! **Repair.** Each region is redrawn by least-squares autoregressive interpolation: an order
//! [`ORDER`] predictor is fitted (autocorrelation, Levinson-Durbin) to up to [`CONTEXT`]
//! samples either side of the click, then the missing samples are chosen to minimise the
//! prediction error over the gap. That follows tones and dense audio far better than a
//! polynomial. Where the context is too short for the predictor (near a file edge) a straight
//! line is drawn; at the very edge of the file, or on silence, the region is skipped.
//! Everything outside the regions is copied through bit for bit, in one
//! [`replace_range`](crate::doc::edit::replace_range), so each operation is one undo step.
//!
//! [`declick`] is the DeClicker ("DeClicker" step); [`auto_click_remove`] is the one-command
//! Automatic Click Remover, whose `threshold` is the same percent as the sensitivity and whose
//! `complexity` sets the widest click: `max_width_ms = complexity / 20`.

mod detect;
mod params;
mod repair;
#[cfg(test)]
mod tests;

pub use detect::{Scan, scan};
pub use params::{
    AUTO_LABEL, AutoParams, CONTEXT, GAP, HIGH_FLOOR, LABEL, LOW_FLOOR, MAX_REGIONS, MAX_REPAIR_WIDTH, ORDER, PEAK_LIMIT, Params, SCALE_FLOOR, WINDOW,
};
pub(crate) use repair::fit;
pub use repair::{auto_click_remove, declick};
