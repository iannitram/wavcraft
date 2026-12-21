//! Peak overview accuracy, memory footprint, and basic waveform column tests.

use super::super::level::FANOUT;
use super::{BLOCK_FRAMES, Document, PEAK_BLOCK, WavePeaks, ramp};

/// The chunked peaks answer exactly as audio-io's whole-slice ones, over a length that is not a
/// multiple of a block or a chunk, so the last chunk is short.
#[test]
fn chunked_peaks_equal_the_in_memory_peaks() {
    let frames = BLOCK_FRAMES * 2 + 12_345;
    let doc = Document::from_buffer(ramp(frames, 2)).unwrap();
    let audio = doc.audio_buffer().unwrap();
    for ch in 0..2 {
        let whole = WavePeaks::from_samples(&audio.channels[ch]);
        let mine = &doc.peaks[ch];
        assert_eq!(mine.len_samples(), whole.len_samples());
        for &(a, b) in &[(0, frames), (0, 32), (31, 33), (1_000, 99_999), (BLOCK_FRAMES - 5, BLOCK_FRAMES + 5), (frames - 7, frames)] {
            assert_eq!(mine.minmax(a, b), whole.minmax(a, b), "channel {ch} range {a}..{b}");
        }
        assert_eq!(mine.columns(0.0, frames as f64, 777), whole.columns(0.0, frames as f64, 777));
    }
}

/// The document holds no whole-channel copy: its peaks are a small fraction of the samples.
#[test]
fn the_document_keeps_only_peaks_not_the_samples() {
    let doc = Document::from_buffer(ramp(1_000_000, 1)).unwrap();
    assert!(doc.peaks[0].bytes() < 1_000_000 * 4 / 8, "{} bytes of peaks", doc.peaks[0].bytes());
}

#[test]
fn waveform_columns_follow_the_audio_at_every_zoom() {
    let doc = Document::from_buffer(ramp(480_000, 2)).unwrap();
    // Zoomed out: 1000 columns over the whole file; the ramp rises on channel 0, falls on 1.
    let out = doc.waveform_columns(0, 0.0, 480_000.0, 1000);
    assert_eq!(out.len(), 1000);
    assert!(out[0].1 < 0.01 && out[999].1 > 0.99, "{:?} {:?}", out[0], out[999]);
    assert!(doc.waveform_columns(1, 0.0, 480_000.0, 1000)[999].0 < -0.99);
    // Zoomed in to one sample per column: each column is exactly its sample.
    let near = doc.waveform_columns(0, 240_000.0, 240_010.0, 10);
    for (i, (lo, hi)) in near.iter().enumerate() {
        let want = (240_000 + i) as f32 / 480_000.0;
        assert_eq!((*lo, *hi), (want, want), "column {i}");
    }
    // Outside the file, a missing channel and broken ranges are silence, never a panic.
    assert_eq!(doc.waveform_columns(0, 480_000.0, 480_100.0, 4), vec![(0.0, 0.0); 4]);
    assert_eq!(doc.waveform_columns(0, -100.0, -1.0, 4), vec![(0.0, 0.0); 4]);
    assert_eq!(doc.waveform_columns(9, 0.0, 100.0, 4), vec![(0.0, 0.0); 4]);
    assert_eq!(doc.waveform_columns(0, f64::NAN, 100.0, 4), vec![(0.0, 0.0); 4]);
    assert_eq!(doc.waveform_columns(0, 100.0, 50.0, 4), vec![(0.0, 0.0); 4]);
    assert!(doc.waveform_columns(0, 0.0, 100.0, 0).is_empty());
}

/// The overview of a 3 h stereo 48 kHz file, by the arithmetic of its levels, is under 64 MB.
#[test]
fn a_three_hour_stereo_overview_fits_in_64_mb() {
    let frames = 3 * 3600 * 48_000usize;
    let level0 = frames.div_ceil(PEAK_BLOCK);
    // Level 0 plus the coarser levels, a third more with FANOUT 4, per channel, 8 bytes each.
    let per_channel = level0 * std::mem::size_of::<(f32, f32)>() * FANOUT / (FANOUT - 1);
    let total = 2 * per_channel;
    assert!(total <= 64_000_000, "{total} bytes");
}
