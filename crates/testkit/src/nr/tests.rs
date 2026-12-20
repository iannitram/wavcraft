//! Unit tests for Noise Reduction measurement and timing helpers.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::TAU;
use std::path::Path;

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

use crate::rng::{DEFAULT_SEED, Rng};

use super::{NrSettings, nr_measure, nr_time};

/// Creates a mono 48 kHz document stored under `dir` from `x`.
fn doc(dir: &Path, x: &[f32]) -> DocState {
    let s = Store::create_with(dir, StoreOptions::default()).unwrap();
    let ch = Channel::from_pieces(x.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()));
    DocState::new(s, vec![ch], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap()
}

#[test]
fn g2_measure_reports_floor_drop_and_speech_change() {
    // 12 s at 48 kHz: 2 s of silence, then 0.5 s bursts of a 1 kHz tone (amplitude 0.3) every
    // second; white noise (uniform, amplitude 0.0367) added everywhere: 20 dB under the bursts.
    let n = 12 * 48_000usize;
    let clean: Vec<f32> =
        (0..n).map(|i| if i >= 96_000 && (i / 24_000) % 2 == 0 { (0.3 * (TAU * 1000.0 * i as f64 / 48_000.0).sin()) as f32 } else { 0.0 }).collect();
    let mut rng = Rng::new(DEFAULT_SEED, "g2-measure");
    let noisy: Vec<f32> = clean.iter().map(|c| c + (0.0367 * rng.signed()) as f32).collect();
    let dir = std::env::temp_dir().join(format!("wavcraft-nr-measure-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (a, b) = (doc(&dir.join("clean"), &clean), doc(&dir.join("noisy"), &noisy));
    let s = NrSettings { reduce_db: 16.0, reduction: 100.0, fft_size: 4096 };
    let m = nr_measure(&a, &b, &s);
    let _ = std::fs::remove_dir_all(&dir);
    let m = m.unwrap();
    println!("{m:?}");
    assert!((14.0..=18.0).contains(&m.floor_drop_db), "floor drop {} dB", m.floor_drop_db);
    assert!(m.speech_change_db.abs() < 1.0, "speech change {} dB", m.speech_change_db);
    assert!(m.print_frames >= 96_000);
}

#[test]
fn g2_time_refuses_bad_scale() {
    // Refused before any file is built, so the folder is never created.
    let dir = std::env::temp_dir().join(format!("wavcraft-nr-time-refuse-{}", std::process::id()));
    let s = NrSettings::default();
    for scale in [0.0, f64::NAN, 0.0001, 101.0] {
        assert!(nr_time(scale, &s, &dir).is_err(), "scale {scale} should be refused");
    }
    assert!(!dir.exists());
}
