//! Unit tests for transcript mel windowing and resampling seams.

use super::filterbank::{filterbank, hz_to_mel, mel_to_hz};
use super::*;
use crate::doc::{Channel, DocState, Piece, SourceFormat};
use crate::resample::{Quality, Resampler};
use crate::store::{BLOCK_FRAMES, Store, StoreOptions};

/// Create a silent synthetic document in a temporary directory.
fn silent_doc(name: &str, rate: u32, channels: usize, frames: u64) -> (std::path::PathBuf, DocState) {
    let dir = std::env::temp_dir().join(format!("wavcraft-mel-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let s = Store::create_with(&dir, StoreOptions::default()).unwrap();
    let chans = (0..channels)
        .map(|_| {
            let mut c = Channel::new();
            c.push_zeros(frames);
            c
        })
        .collect();
    (dir, DocState::new(s, chans, rate, SourceFormat::synthetic(rate, channels as u16)).unwrap())
}

/// Create a synthetic document backed by the provided per-channel slices.
fn doc_of(name: &str, rate: u32, data: &[Vec<f32>]) -> (std::path::PathBuf, DocState) {
    let dir = std::env::temp_dir().join(format!("wavcraft-mel-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let s = Store::create_with(&dir, StoreOptions::default()).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    (dir, DocState::new(s, chans, rate, SourceFormat::synthetic(rate, data.len() as u16)).unwrap())
}

#[test]
fn a_65_s_file_makes_3_windows() {
    // Two channels, 0.5 and 0.25: the mono mix is 0.375 for 65 s, then the padding is 0.
    let frames = 65 * 48_000;
    let (dir, d) = doc_of("65s", 48_000, &[vec![0.5; frames], vec![0.25; frames]]);
    let w = windows(&d);
    assert_eq!(w.total(), 3);
    let all: Vec<Window> = w.map(|w| w.unwrap()).collect();
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|w| w.samples.len() == WINDOW_SAMPLES));
    assert_eq!(all.iter().map(|w| w.index).collect::<Vec<_>>(), vec![0, 1, 2]);
    // DC passes the resampler at unity; the edges of the file are left out.
    assert!(all[0].samples[1_000..].iter().all(|v| (v - 0.375).abs() < 1e-3));
    assert!(all[1].samples.iter().all(|v| (v - 0.375).abs() < 1e-3), "a middle window has no edge");
    let last = &all[2].samples;
    let end = 5 * 16_000; // 65 s is 5 s into the third window
    assert!(last[..end - 1_000].iter().all(|v| (v - 0.375).abs() < 1e-3));
    assert!(last[end..].iter().all(|v| *v == 0.0), "the last window is zero padded");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_16k_file_is_copied_exactly() {
    let data: Vec<f32> = (0..20_000).map(|i| (i % 100) as f32 / 100.0).collect();
    let (dir, d) = doc_of("16k", 16_000, std::slice::from_ref(&data));
    let all: Vec<Window> = windows(&d).map(|w| w.unwrap()).collect();
    assert_eq!(all.len(), 1);
    assert_eq!(&all[0].samples[..20_000], &data[..]);
    assert!(all[0].samples[20_000..].iter().all(|v| *v == 0.0));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_seam_between_windows_matches_one_long_resample() {
    // A stereo sweep at 44.1 kHz: around each seam the streamed windows give the samples a
    // resample of the whole signal at once gives (each window reads its kernel reach).
    let frames = 61 * 44_100;
    let l: Vec<f32> = (0..frames).map(|i| (i as f64 * 0.013 + (i as f64 * 1e-6).powi(2)).sin() as f32 * 0.5).collect();
    let r: Vec<f32> = (0..frames).map(|i| (i as f64 * 0.071).cos() as f32 * 0.25).collect();
    let mono: Vec<f32> = l.iter().zip(&r).map(|(a, b)| a * 0.5 + b * 0.5).collect();
    let (dir, d) = doc_of("seam", 44_100, &[l, r]);
    let all: Vec<Window> = windows(&d).map(|w| w.unwrap()).collect();
    assert_eq!(all.len(), 3);
    let rs = Resampler::new(44_100, SAMPLE_RATE, Quality::High);
    for (k, w) in all.iter().enumerate() {
        for i in (0..200).chain(WINDOW_SAMPLES - 200..WINDOW_SAMPLES) {
            let n = (k * WINDOW_SAMPLES + i) as f64;
            let want = rs.sample_at(&mono, n * rs.ratio());
            assert!((w.samples[i] - want).abs() < 1e-5, "window {k} sample {i}: {} vs {want}", w.samples[i]);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_empty_file_makes_no_windows() {
    let (dir, d) = silent_doc("empty", 48_000, 1, 0);
    assert_eq!(windows(&d).total(), 0);
    assert_eq!(windows(&d).count(), 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn offsets_at_44k1_are_whole_frames() {
    let (dir, d) = silent_doc("44k1", 44_100, 1, 91 * 44_100);
    let offsets: Vec<u64> = windows(&d).map(|w| w.unwrap().offset).collect();
    assert_eq!(offsets, vec![0, 1_323_000, 2_646_000, 3_969_000]);
    assert_eq!(source_frame(16_000, 44_100), 44_100);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn offsets_at_48k_are_0_1440000_2880000() {
    let (dir, d) = silent_doc("offsets", 48_000, 1, 65 * 48_000);
    let offsets: Vec<u64> = windows(&d).map(|w| w.unwrap().offset).collect();
    assert_eq!(offsets, vec![0, 1_440_000, 2_880_000]);
    let _ = std::fs::remove_dir_all(dir);
}

#[path = "tests/features.rs"]
mod features;
