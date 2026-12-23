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
    /// A refine call analysed nothing: calling again would only spin, so it is left alone until
    /// the next edit.
    stalled: bool,
}

/// A reader of each channel of `state`.
pub(super) fn sources(state: &DocState) -> Vec<StoreChannel<'_>> {
    (0..state.channel_count()).map(|ch| StoreChannel::new(state, ch)).collect()
}

impl Overviews {
    /// Analyse all of `state` for `job`.
    pub(super) fn build(job: &Job, state: &DocState) -> Overviews {
        let channels = sources(state).iter().map(|samples| Overview::build_from(samples, &job.params)).collect();
        Overviews { generation: job.generation, params: job.params, channels, state: state.clone(), stalled: false }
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
        self.stalled = false;
    }

    /// Whether any channel has provisional blocks that refining can still work on.
    pub(super) fn is_provisional(&self) -> bool {
        !self.stalled && self.channels.iter().any(Overview::is_provisional)
    }

    /// Analyse one more chunk of provisional blocks and say whether to call again.
    pub(super) fn refine(&mut self) -> bool {
        let sources = sources(&self.state);
        let next = self.channels.iter_mut().zip(&sources).find(|(o, _)| o.is_provisional());
        // Progress: the channel has more to do after this call, or it is finished.
        let progress = next.is_some_and(|(overview, samples)| overview.refine(samples, &self.params) || !overview.is_provisional());
        self.stalled = !progress;
        self.is_provisional()
    }
}

#[cfg(test)]
mod tests {
    use wavcraft_core::{AudioBuffer, Document};

    use super::*;
    use crate::spectrum::Job;
    use wavcraft_core::spectrogram::Columns;

    #[test]
    fn refining_that_gets_nowhere_is_not_asked_for_again() {
        let wave: Vec<f32> = (0..400_000u32).map(|i| (i as f32 * 0.37).sin()).collect();
        let before = Document::from_buffer(AudioBuffer { sample_rate: 8_000, channels: vec![wave] }).unwrap().state;
        let all = wavcraft_core::doc::edit::ChannelMask::ALL;
        let none = wavcraft_core::doc::edit::Crossfades::NONE;
        let after = wavcraft_core::doc::edit::delete(&before, 100_000..101_443, all, none).unwrap().state;
        let params = SpectrogramParams { fft_size: 256, ..SpectrogramParams::default() };
        let job = Job { generation: 1, columns: Columns::covering(0.0, 400_000.0, 4_096.0, &params), rows: 48, params };
        let mut held = Overviews::build(&job, &before);
        held.follow(&after, 2);
        assert!(held.is_provisional());
        // Samples that are not the ones described: nothing can be analysed from them.
        held.state = before;
        assert!(!held.refine() && !held.is_provisional());
    }
}
