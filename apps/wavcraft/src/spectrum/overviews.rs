//! The overviews the worker keeps for one state of the open file, and how they follow an edit.

use std::sync::Arc;

use wavcraft_core::DocState;
use wavcraft_core::SpectrogramParams;
use wavcraft_core::document::StoreChannel;
use wavcraft_core::spectrogram::Overview;

use super::Job;

/// One overview per channel of one file, for one FFT length, window and dB scale.
#[derive(Clone)]
pub(super) struct Overviews {
    pub(super) generation: usize,
    params: SpectrogramParams,
    pub(super) channels: Vec<Overview>,
    state: DocState,
}

/// A reader of each channel of `state`.
pub(super) fn sources(state: &DocState) -> Vec<StoreChannel<'_>> {
    (0..state.channel_count()).map(|ch| StoreChannel::new(state, ch)).collect()
}

impl Overviews {
    /// Analyse all of `state` for `job`.
    pub(super) fn build(job: &Job, state: &DocState) -> Overviews {
        let channels = sources(state).iter().map(|samples| Overview::build_from(samples, &job.params)).collect();
        Overviews { generation: job.generation, params: job.params, channels, state: state.clone() }
    }

    /// Whether these were built from a file like `state` with `job`'s analysis. The frequency
    /// axis may differ.
    pub(super) fn serve(&self, job: &Job, state: &DocState) -> bool {
        // Compared as bits, so a scale that is not a number is built for once, not for every picture.
        let analysis = |p: &SpectrogramParams| (p.fft_size, p.window, p.floor_db.to_bits(), p.ceil_db.to_bits());
        analysis(&self.params) == analysis(&job.params) && self.channels.len() == state.channel_count()
    }

    /// Whether `state` has the same piece table as the one these describe: every channel is the
    /// same `Channel`, and the same length. Undo and redo keep the pieces.
    pub(super) fn same_table(&self, state: &DocState) -> bool {
        let held = &self.state;
        held.channel_count() == state.channel_count()
            && held.len_frames() == state.len_frames()
            && (0..held.channel_count()).all(|ch| matches!((held.channel(ch), state.channel(ch)), (Some(x), Some(y)) if Arc::ptr_eq(x, y)))
    }

    /// Carry each channel to `state`, reusing the audio the step only moved.
    pub(super) fn follow(&mut self, state: &DocState, generation: usize) {
        for (ch, overview) in self.channels.iter_mut().enumerate() {
            if let (Some(old), Some(new)) = (self.state.channel(ch), state.channel(ch)) {
                overview.follow(old, new);
            }
        }
        self.state = state.clone();
        self.generation = generation;
    }

    /// Whether any channel has provisional blocks left.
    pub(super) fn is_provisional(&self) -> bool {
        self.channels.iter().any(Overview::is_provisional)
    }

    /// Analyse one more chunk of provisional blocks and say whether any are left.
    pub(super) fn refine(&mut self) -> bool {
        let sources = sources(&self.state);
        if let Some((overview, samples)) = self.channels.iter_mut().zip(&sources).find(|(o, _)| o.is_provisional()) {
            overview.refine(samples, &self.params);
        }
        self.is_provisional()
    }
}
