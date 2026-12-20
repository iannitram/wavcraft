//! Incremental overview updates and cache trimming across history steps.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use soundcraft_audio_io::AudioInfo;

use super::{Document, FULL_BUILD_OVER, OpenError, PeakBlockCache, PeakReport, WavePeaks};
use crate::doc::DocState;
use crate::doc::span::EditSpan;
use crate::store::BlockId;

impl Document {
    /// Show a new history state without rereading unchanged audio. The same piece-table
    /// diff handles edits, undo, redo and arbitrary History panel jumps.
    pub fn after_step(&self, state: DocState) -> Result<Document, OpenError> {
        if state.len_frames() == 0 {
            return Err(OpenError::Empty);
        }
        let started = std::time::Instant::now();
        let span = EditSpan::between(&self.state, &state);
        // A change past half the document touches nearly every block: rebuild in full, which is
        // what open does, instead of walking each block of the span.
        let (num, den) = FULL_BUILD_OVER;
        let full_rebuild = span.inserted.max(span.removed).saturating_mul(den) > state.len_frames().saturating_mul(num);
        let peaks = if full_rebuild {
            Self::build_all(&state, &self.peak_blocks)?
        } else {
            let mut peaks = Vec::with_capacity(state.channel_count());
            for ch in 0..state.channel_count() {
                let previous = self.peaks.get(ch).zip(self.state.channel(ch)).map(|(p, channel)| (p, channel.as_ref(), span));
                peaks.push(WavePeaks::updated(&state, ch, previous, Some(&self.peak_blocks)).map_err(|e| OpenError::Io(e.to_string()))?);
            }
            peaks
        };
        Self::trim_blocks(&state, &self.peak_blocks);
        let src = state.source();
        let info = AudioInfo {
            format: src.format,
            sample_format: src.sample_format,
            sample_rate: state.sample_rate(),
            channels: u16::try_from(state.channel_count()).unwrap_or(u16::MAX),
            frames: state.len_frames(),
            bwf: src.bwf.clone(),
        };
        let peak_report = PeakReport { full_rebuild, ..PeakReport::off(started.elapsed().as_secs_f64() * 1000.0) };
        Ok(Document { path: self.path.clone(), info, state, peaks, peak_report, peak_blocks: Arc::clone(&self.peak_blocks) })
    }

    /// Every channel's overview from scratch, one thread per channel, sharing `cache`.
    pub(super) fn build_all(state: &DocState, cache: &Mutex<PeakBlockCache>) -> Result<Vec<WavePeaks>, OpenError> {
        let built: Vec<std::io::Result<WavePeaks>> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..state.channel_count()).map(|ch| (ch, s.spawn(move || WavePeaks::build_shared(state, ch, cache)))).collect();
            jobs.into_iter()
                .map(|(ch, job)| job.join().unwrap_or_else(|_| Err(std::io::Error::other(format!("the peaks thread of channel {ch} panicked")))))
                .collect()
        });
        built.into_iter().collect::<Result<Vec<_>, _>>().map_err(|e| OpenError::Io(e.to_string()))
    }

    /// Let go of cached blocks that no step in history still holds (see [`PeakBlockCache::trim`]).
    fn trim_blocks(state: &DocState, cache: &Mutex<PeakBlockCache>) {
        let live: HashSet<BlockId> =
            (0..state.channel_count()).filter_map(|ch| state.channel(ch)).flat_map(|c| c.pieces().iter().map(|p| p.block().id())).collect();
        if let Ok(mut cache) = cache.lock() {
            cache.trim(&live);
        }
    }
}
