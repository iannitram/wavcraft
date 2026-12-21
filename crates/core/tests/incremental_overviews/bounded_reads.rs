//! Bounded-read tests for small edits on incremental overviews.

use std::sync::atomic::{AtomicUsize, Ordering};

use wavcraft_core::doc::edit::{self, ChannelMask};
use wavcraft_core::doc::span::EditSpan;
use wavcraft_core::document::{Document, StoreChannel, WavePeaks};
use wavcraft_core::spectrogram::{Columns, Overview, Samples, SpectrogramParams};

use super::{NONE, spiky};

struct CountingSamples<'a> {
    source: StoreChannel<'a>,
    frames: AtomicUsize,
}

impl Samples for CountingSamples<'_> {
    /// Return the total number of frames in the underlying store channel.
    fn len(&self) -> usize {
        self.source.len()
    }

    /// Read samples while accumulating the total frame count requested.
    fn read(&self, start: usize, out: &mut [f32]) {
        self.frames.fetch_add(out.len(), Ordering::Relaxed);
        self.source.read(start, out);
    }
}

#[test]
fn small_edits_read_a_bounded_amount_independent_of_document_length() {
    for frames in [2_100_013, 8_000_031] {
        let doc = Document::from_buffer(spiky(frames)).unwrap();
        let params = SpectrogramParams::default();
        let overview = Overview::build_from(&StoreChannel::new(&doc.state, 0), &params);
        for edit in [
            edit::silence(&doc.state, frames as u64 / 2 + 7..frames as u64 / 2 + 4_106, ChannelMask::ALL, NONE).unwrap(),
            edit::delete(&doc.state, 37..38, ChannelMask::ALL, NONE).unwrap(),
            edit::insert_silence(&doc.state, 37, 1, NONE).unwrap(),
        ] {
            let before = doc.state.store().cache_stats();
            let next = doc.after_step(edit.state).unwrap();
            let after = next.state.store().cache_stats();
            // Every store read loads at most BLOCK_FRAMES, even on a cache miss.
            assert!((after.hits + after.misses - before.hits - before.misses) <= 16, "waveform reread the suffix of {frames} frames");
            let span = EditSpan::between(&doc.state, &next.state);
            let mut updated = overview.clone();
            let samples = CountingSamples { source: StoreChannel::new(&next.state, 0), frames: AtomicUsize::new(0) };
            updated.after_step(span, samples.len());
            assert_eq!(samples.frames.load(Ordering::Relaxed), 0);
            let columns = Columns::covering(span.at as f64, span.at as f64 + 20_000.0, 4_000.0, &params);
            updated.refresh_visible(&samples, &params, columns);
            assert!(samples.frames.load(Ordering::Relaxed) <= 4 * 16 * params.fft_size, "spectral refresh read outside the view");
        }
        let cropped = edit::crop(&doc.state, 313..frames as u64 - 727, ChannelMask::ALL, NONE).unwrap().state;
        let before = doc.state.store().cache_stats();
        let next = doc.after_step(cropped).unwrap();
        let after = next.state.store().cache_stats();
        assert!(after.hits + after.misses - before.hits - before.misses <= 8, "crop reread its surviving middle");
        for ch in 0..2 {
            assert_eq!(next.peaks[ch], WavePeaks::build(&next.state, ch).unwrap());
        }
    }
}
