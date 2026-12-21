//! Zoomed waveform column accuracy tests across arbitrary offsets and sample-per-column ratios.

use super::super::level::FANOUT;
use super::super::peaks::PEAK_MIN_SPAN;
use super::{Document, PEAK_BLOCK, spiky};

/// (min, max) of a slice, `(0, 0)` when empty: the same answer as a column of silence.
fn range_of(s: &[f32]) -> (f32, f32) {
    if s.is_empty() {
        return (0.0, 0.0);
    }
    s.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |m, &v| (m.0.min(v), m.1.max(v)))
}

/// The frames column `c` of a view `[start, start + per_col * cols)` covers, as
/// `waveform_columns` takes them: `floor(a)..ceil(b)`, clamped to the data. `None` outside it.
fn column_frames(len: usize, start: f64, per_col: f64, c: usize) -> Option<std::ops::Range<usize>> {
    let a = start + per_col * c as f64;
    let b = a + per_col;
    if b <= 0.0 || a >= len as f64 {
        return None;
    }
    let first = a.max(0.0).floor() as usize;
    let last = (b.ceil() as usize).clamp(first + 1, len);
    Some(first..last)
}

/// Every column of a view matches the samples: exactly where it is drawn from the store (a
/// column narrower than `PEAK_MIN_SPAN`), and otherwise containing the column's own range and
/// within one block of it on each side.
fn assert_columns_match(doc: &Document, samples: &[f32], ch: usize, start: usize, spp: usize, cols: usize) {
    let per_col = spp as f64;
    let out = doc.waveform_columns(ch, start as f64, (start + spp * cols) as f64, cols);
    assert_eq!(out.len(), cols);
    let from_store = per_col < PEAK_MIN_SPAN;
    for (c, &got) in out.iter().enumerate() {
        let own = column_frames(samples.len(), start as f64, per_col, c);
        let exact = own.clone().map_or((0.0, 0.0), |r| range_of(&samples[r]));
        let ctx = format!("channel {ch}, start {start}, {spp} samples a column, column {c}");
        if from_store {
            assert_eq!(got, exact, "{ctx}: read from the store, so exact");
            continue;
        }
        assert!(got.0 <= exact.0 && got.1 >= exact.1, "{ctx}: {got:?} does not contain the exact {exact:?}");
        if let Some(r) = own {
            let wide = r.start.saturating_sub(PEAK_BLOCK)..(r.end + PEAK_BLOCK).min(samples.len());
            let outer = range_of(&samples[wide]);
            assert!(got.0 >= outer.0 && got.1 <= outer.1, "{ctx}: {got:?} is wider than one block around {exact:?} (outer {outer:?})");
        }
    }
}

/// Zoomed detail at any zoom, at offsets in the middle and the last tenth of a file longer than
/// the second-coarsest level's blocks, matches the samples: exactly from the store, within one
/// overview block otherwise.
#[test]
fn zoomed_columns_match_the_samples_at_every_zoom_and_offset() {
    const FRAMES: usize = 4_500_000;
    let audio = spiky(FRAMES);
    let doc = Document::from_buffer(audio.clone()).unwrap();
    // The file is longer than the span of the second-coarsest level's blocks.
    let levels = doc.peaks[0].to_parts().1.len();
    assert!(FRAMES > PEAK_BLOCK * FANOUT.pow(levels.saturating_sub(2) as u32), "{levels} levels");
    // Offsets: 2,000,003 (middle, not block-aligned), 4,100,011 (last tenth, not aligned).
    for (ch, samples) in audio.channels.iter().enumerate().take(2) {
        for &spp in &[1usize, 7, 64, 300, 2_048, 50_000] {
            for &start in &[2_000_003usize, 4_100_011] {
                let cols = ((FRAMES - start) / spp).min(1_000);
                assert_columns_match(&doc, samples, ch, start, spp, cols);
            }
        }
        // The whole file in 1,000 columns, from the start.
        assert_columns_match(&doc, samples, ch, 0, FRAMES / 1_000, 1_000);
    }
}
