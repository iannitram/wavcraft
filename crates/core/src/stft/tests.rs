//! Unit tests for the STFT engine, chunked overlap-add invariance, and masked blending.

use super::{MAX_FFT, MIN_FFT, Placement, Stft, blend_in_band};

#[test]
fn new_validates_fft_size_and_overlap() {
    assert!(Stft::new(MIN_FFT, 50).is_ok());
    assert!(Stft::new(MAX_FFT, 75).is_ok());
    assert!(Stft::new(32, 50).is_err());
    assert!(Stft::new(100, 50).is_err());
    assert!(Stft::new(128, 60).is_err());
    let plan = Stft::new(256, 75);
    assert!(plan.is_ok());
    if let Ok(stft) = plan {
        assert_eq!(stft.size(), 256);
        assert_eq!(stft.hop(), 64);
        assert_eq!(stft.bins(), 129);
        assert!(stft.window_energy() > 0.0);
    }
}

#[test]
fn identity_round_trip_matches_single_pass_and_chunked() {
    let input: Vec<f32> = (0..512).map(|i| (i as f32 * 0.07).sin()).collect();
    for overlap in [50, 75] {
        let Ok(stft) = Stft::new(128, overlap) else {
            return;
        };
        let mut full = vec![0.0f32; input.len()];
        stft.process(&input, &mut full, Placement { input_abs: 0, out_abs: 0, grid: 0, warmup: 0 }, |_| {});
        for (a, b) in full.iter().zip(&input) {
            assert!((a - b).abs() < 1e-4, "overlap {overlap}: {a} vs {b}");
        }
        let mut chunked = vec![0.0f32; input.len()];
        stft.process(&input, &mut chunked[..200], Placement { input_abs: 0, out_abs: 0, grid: 0, warmup: 0 }, |_| {});
        stft.process(&input, &mut chunked[200..], Placement { input_abs: 0, out_abs: 200, grid: 0, warmup: 0 }, |_| {});
        for (a, b) in chunked.iter().zip(&full) {
            assert!((a - b).abs() < 1e-6);
        }
    }
}

#[test]
fn blend_in_band_respects_zero_and_one_masks_and_errors() {
    let Ok(stft) = Stft::new(128, 75) else {
        return;
    };
    let untouched: Vec<f32> = (0..256).map(|i| (i as f32 * 0.05).cos()).collect();
    let processed: Vec<f32> = untouched.iter().map(|s| s * 0.5).collect();
    assert!(blend_in_band(&stft, &untouched, &processed[..10], 0, 48_000, |_, _| 1.0).is_err());
    assert!(blend_in_band(&stft, &untouched, &processed, 0, 0, |_, _| 1.0).is_err());
    let zero = blend_in_band(&stft, &untouched, &processed, 0, 48_000, |_, _| 0.0);
    assert_eq!(zero.ok(), Some(untouched.clone()));
    let one = blend_in_band(&stft, &untouched, &processed, 0, 48_000, |_, _| 1.0);
    assert!(one.is_ok());
    if let Ok(out) = one {
        for (a, b) in out.iter().zip(&processed) {
            assert!((a - b).abs() < 1e-4);
        }
    }
}

#[test]
fn blend_in_band_treats_nan_mask_as_zero_and_empty_is_ok() {
    let Ok(stft) = Stft::new(128, 50) else {
        return;
    };
    let empty = blend_in_band(&stft, &[], &[], 0, 48_000, |_, _| 1.0);
    assert_eq!(empty.ok(), Some(Vec::new()));
    let untouched = vec![0.25f32; 128];
    let processed = vec![-0.5f32; 128];
    let blended = blend_in_band(&stft, &untouched, &processed, 0, 48_000, |_, _| f32::NAN);
    assert_eq!(blended.ok(), Some(untouched));
}
