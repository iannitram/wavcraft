//! Multi-resolution per-channel waveform peak overviews (`WavePeaks`).

mod build;
mod parts;
mod query;

use std::sync::Arc;

use super::level::Level;

/// Samples per level-0 block of the peaks.
///
/// Sized for a 3 h stereo 48 kHz file (518.4 M frames). Level 0 is one `(f32, f32)` (8 bytes) per
/// block: 518.4 M / 256 = 2.025 M blocks = 16.2 MB a channel. The coarser levels add a third
/// (`FANOUT` 4): 21.6 MB a channel, 43.2 MB for two, under the 64 MB budget. At 32 it was 346 MB.
pub const PEAK_BLOCK: usize = 256;
/// Columns a span of at least this many frames is drawn from the peaks; closer in, from samples.
/// Eight blocks: a column's edge slack (at most one block on each side) is at most an eighth of it.
pub(super) const PEAK_MIN_SPAN: f64 = (8 * PEAK_BLOCK) as f64;

/// Multi-resolution min/max overview of one channel, built from chunked store reads.
/// Blocks follow each piece's source grid, with short blocks at splice boundaries, so
/// an unaligned shift never requires rereading the unchanged suffix. Coarser levels
/// merge groups of four level-0 blocks. NaN samples are ignored.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WavePeaks {
    len: usize,
    pub(super) levels: Arc<Vec<Level>>,
    /// (exclusive frame end, exclusive block end, first block length). Runs keep the
    /// source grid after a splice without an extra frame position per level-0 block.
    runs: Arc<Vec<(usize, usize, usize)>>,
}
