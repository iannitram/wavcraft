//! Amplitude statistics (roadmap A313, A316): per channel peak and where it is, minimum and
//! maximum sample, possibly clipped runs, DC offset, RMS over a window (minimum, maximum,
//! average, total), dynamic range and the bit depth the samples actually use.
//!
//! The maths is streamed: [`ChannelScan::add`] takes chunks in order, so a scan never needs the
//! whole file in memory. [`scan`] feeds it from a [`DocState`](crate::doc::DocState) in 64 K-frame
//! chunks with progress and a cancel flag. Loudness (LUFS, true peak) is not here; it lives with
//! the loudness measurement.
//!
//! Definitions (what the numbers mean):
//! - Levels are linear, 1.0 is full scale; `*_db` helpers give dBFS (`-inf` for 0).
//! - A *possibly clipped run* is two or more consecutive samples of the same sign at or above
//!   [`CLIP_LEVEL`] in magnitude. The run is reported by its first frame.
//! - *DC offset* is the mean sample value (fraction of full scale; `dc_percent` is x 100).
//! - *RMS window*: the selection is cut into windows of `window_frames` from its start; each full
//!   window has an RMS. Minimum, maximum and average (arithmetic mean of the window RMS values)
//!   are over those windows; a trailing part-window is ignored unless it is all there is. *Total*
//!   RMS is over every sample.
//! - *Dynamic range* is the loudest window RMS over the quietest window RMS that is not digital
//!   silence, in dB (`None` when there is no such window).
//! - *Bit depth* is the smallest number of bits (1..=24) in which every sample is a whole
//!   number of steps; samples that are not multiples of 2^-23 count as float (32). All zeros: 0.

mod channel_scan;
mod scanner;
mod types;

#[cfg(test)]
mod tests;

pub use channel_scan::ChannelScan;
pub use scanner::{scan, scan_with};
pub use types::{
    CLIP_LEVEL, ChannelStats, DEFAULT_RMS_WINDOW_MS, MAX_CLIP_RUNS_KEPT, MIN_CLIP_RUN, RmsReference, RmsSettings, SCAN_CHUNK_FRAMES, Stats, to_db,
};
