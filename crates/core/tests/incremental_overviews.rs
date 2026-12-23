//! An edit and a history traversal use the same overview path. Shifted waveform
//! blocks retain their source grid; FFT blocks explicitly report whether they are fresh.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "incremental_overviews/bounded_reads.rs"]
mod bounded_reads;
#[path = "incremental_overviews/follow_reuse.rs"]
mod follow_reuse;
#[path = "incremental_overviews/history_and_undo.rs"]
mod history_and_undo;
#[path = "incremental_overviews/suffix_and_spans.rs"]
mod suffix_and_spans;

use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades};
use wavcraft_core::doc::span::EditSpan;
use wavcraft_core::document::{Document, StoreChannel, WavePeaks};
use wavcraft_core::spectrogram::{self, Columns, Overview, Samples, SpectrogramParams};
use wavcraft_core::{AudioBuffer, DocState};

const NONE: Crossfades = Crossfades::NONE;

/// Generate a stereo test buffer with deterministic noise, a sine bed, and periodic spikes.
fn spiky(frames: usize) -> AudioBuffer {
    let mut seed = 0x2545_f491u32;
    let channels = (0..2)
        .map(|ch| {
            (0..frames)
                .map(|i| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
                    let spike = if i % 99_991 == 1_234 * (ch + 1) {
                        0.99
                    } else if i % 65_521 == 7 {
                        -0.97
                    } else {
                        0.0
                    };
                    (0.5 * (i as f32 * 0.002 * (ch + 1) as f32).sin() + 0.3 * noise + spike).clamp(-1.0, 1.0)
                })
                .collect()
        })
        .collect();
    AudioBuffer { sample_rate: 48_000, channels }
}

/// Apply `state` to `doc` and verify waveform peaks and spectral overviews match a full rebuild.
fn verify_step(doc: &mut Document, overviews: &mut [Overview], state: DocState, params: &SpectrogramParams) {
    let span = EditSpan::between(&doc.state, &state);
    *doc = doc.after_step(state).unwrap();
    for (ch, overview) in overviews.iter_mut().enumerate() {
        assert_eq!(doc.peaks[ch], WavePeaks::build(&doc.state, ch).unwrap(), "all waveform levels, channel {ch}, {span:?}");
        let samples = StoreChannel::new(&doc.state, ch);
        overview.after_step(span, samples.len());
        let full = Overview::build_from(&samples, params);
        for ((fresh, got), (full_fresh, want)) in overview.blocks().zip(full.blocks()) {
            assert!(full_fresh);
            if fresh {
                assert_eq!(got, want, "fresh FFT block, channel {ch}, {span:?}");
            }
        }
        if span.inserted != span.removed && (span.inserted as i128 - span.removed as i128) % (8 * params.fft_size) as i128 != 0 {
            assert!(overview.blocks().any(|(fresh, _)| !fresh), "shifted FFT blocks must be marked stale");
        }
        // Refresh a view across the splice and compare the rendered pixels as well as blocks.
        let columns =
            Columns::covering(span.at.saturating_sub(30_000) as f64, (span.at + 40_000).min(doc.state.len_frames()) as f64, 8_000.0, params);
        overview.refresh_visible(&samples, params, columns);
        assert_eq!(
            spectrogram::render_columns_from(&samples, doc.sample_rate(), columns, 32, params, Some(overview)),
            spectrogram::render_columns_from(&samples, doc.sample_rate(), columns, 32, params, Some(&full))
        );
        overview.refresh_blocks(&samples, params, 0..usize::MAX);
        assert_eq!(*overview, full, "all FFT blocks after lazy refresh, channel {ch}, {span:?}");
        // Source-aligned waveform columns contain every sharp feature and add at most
        // one PEAK_BLOCK of slack at either edge after arbitrary shifts.
        let start = (span.at as usize).saturating_sub(1_031).min(doc.frames() - 1);
        let end = (start + 8_003).min(doc.frames());
        let mut audio = vec![0.0; end - start];
        doc.state.read(ch, start as u64, &mut audio).unwrap();
        let (lo, hi) = doc.peaks[ch].minmax(start, end);
        assert!(audio.iter().all(|sample| *sample >= lo && *sample <= hi));
    }
}

/// Each channel's overview after a step equals a full build; returns the step's document and the
/// store block loads it took.
fn step_and_check(doc: &Document, state: DocState) -> (Document, u64) {
    let before = doc.state.store().cache_stats();
    let next = doc.after_step(state).unwrap();
    let after = next.state.store().cache_stats();
    for ch in 0..next.channels() {
        assert_eq!(next.peaks[ch], WavePeaks::build(&next.state, ch).unwrap(), "all waveform levels, channel {ch}");
    }
    let loads = after.hits + after.misses - before.hits - before.misses;
    (next, loads)
}

/// Apply a constant gain factor across `range` and return the resulting `DocState`.
fn gain_state(state: &DocState, range: std::ops::Range<u64>) -> DocState {
    edit::replace_range(state, range, ChannelMask::ALL, "Gain", NONE, &AtomicBool::new(false), |_, input, output| {
        for (source, dest) in input.iter().zip(output) {
            for (s, d) in source.iter().zip(dest.iter_mut()) {
                *d = *s * 0.37;
            }
        }
        Ok(())
    })
    .unwrap()
    .state
}
