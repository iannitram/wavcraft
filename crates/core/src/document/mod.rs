//! The open file: the document in the session store, and per-channel waveform peaks.
//!
//! A file is opened by streaming it into the session store ([`crate::io::open`]). Since task 05
//! nothing reads it back whole: the waveform, the spectrogram and the player read frames through
//! [`DocState::read`] in bounded chunks, so memory stays flat however long the file is. What a
//! document keeps in RAM besides the store's block cache is the peaks, about 1/24 of a byte a
//! sample.

mod cache;
mod level;
mod open;
mod peaks;
mod properties;
mod store_channel;
#[cfg(test)]
mod tests;
mod update;
mod waveform;

#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;
#[cfg(test)]
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use soundcraft_audio_io::AudioInfo;
#[cfg(test)]
use soundcraft_audio_io::{AudioBuffer, FileFormat, SampleFormat};

use crate::doc::DocState;
pub use crate::io::OpenError;
#[cfg(test)]
use crate::io::OpenOptions;
#[cfg(test)]
use crate::store::BLOCK_FRAMES;

pub use cache::{BLOCK_CACHE_BYTES, PeakBlockCache};
pub use peaks::{PEAK_BLOCK, WavePeaks};
pub use store_channel::StoreChannel;

/// A change covering more than this share of the document (its larger side over the new length)
/// rebuilds the overviews in full, one thread per channel, instead of block by block. Past about
/// half, almost every block is new anyway and the per-block walk only adds overhead.
const FULL_BUILD_OVER: (u64, u64) = (1, 2);

/// One audio file open in the session store.
#[derive(Debug, Clone)]
pub struct Document {
    /// Where the file came from (empty for a document made in memory).
    pub path: PathBuf,
    /// What the file said about itself: format, bit depth, rate, channels.
    pub info: AudioInfo,
    /// The document in the session store: the one place the samples live.
    pub state: DocState,
    /// One waveform overview per channel, for drawing at any zoom.
    pub peaks: Vec<WavePeaks>,
    /// How the overviews were made at open (see [`PeakReport`]).
    pub peak_report: PeakReport,
    /// Level-0 summaries of the blocks in this document's history, shared by every step (see
    /// [`PeakBlockCache`]). `after_step` hands the same cache to the new document.
    pub peak_blocks: Arc<Mutex<PeakBlockCache>>,
}

/// How a document's waveform overviews came about, for the status line and scripted checks.
#[derive(Debug, Clone, PartialEq)]
pub struct PeakReport {
    /// `off` (no cache folder, or not opened from a file), `hit` (loaded from the cache), or
    /// `miss`, `stale`, `corrupt` (computed, and saved for next time).
    pub result: &'static str,
    /// Milliseconds spent loading (on a hit) or computing the overviews.
    pub ms: f64,
    /// Why the cache file could not be written, if it could not.
    pub write_error: Option<String>,
    /// For a history step: whether the change was past [`FULL_BUILD_OVER`] and the overviews were
    /// rebuilt in full rather than updated block by block.
    pub full_rebuild: bool,
}

impl PeakReport {
    /// Create a default `off` report with the given elapsed milliseconds.
    fn off(ms: f64) -> PeakReport {
        PeakReport { result: "off", ms, write_error: None, full_rebuild: false }
    }
}
