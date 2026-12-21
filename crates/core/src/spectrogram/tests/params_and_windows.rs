//! Window coefficients, frequency-axis edges, decibel-range clamping, and FFT size stepping tests.

use crate::settings::SpecWindow;

use super::*;

#[test]
fn the_frequency_axis_runs_high_to_low_inside_the_range() {
    let p = SpectrogramParams::default();
    assert_eq!(p.range_hz(48_000), (40.0, 24_000.0));
    assert_eq!(p.range_hz(16_000), (40.0, 8_000.0), "clamped to Nyquist");
    assert!((p.row_edge_hz(0, 100, 48_000) - 24_000.0).abs() < 1.0);
    assert!((p.row_edge_hz(100, 100, 48_000) - 40.0).abs() < 0.01);
    let edges: Vec<f32> = (0..=100).map(|r| p.row_edge_hz(r, 100, 48_000)).collect();
    assert!(edges.windows(2).all(|w| w[0] > w[1]));
}

#[test]
fn windows_have_their_known_coefficients() {
    let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
    // Periodic form, n = 8: the start is a0 - a1 + a2 - a3, the middle (i = 4) the sum with
    // alternating signs flipped, and i = 2 sits at a quarter turn where only even terms stay.
    let hann = window_coefficients(SpecWindow::Hann, 8);
    assert!(close(hann[0], 0.0) && close(hann[4], 1.0) && close(hann[2], 0.5) && close(hann[1], 0.146_446_6));
    let hamming = window_coefficients(SpecWindow::Hamming, 8);
    assert!(close(hamming[0], 0.08) && close(hamming[4], 1.0) && close(hamming[2], 0.54));
    let blackman = window_coefficients(SpecWindow::Blackman, 8);
    assert!(close(blackman[0], 0.0) && close(blackman[4], 1.0) && close(blackman[2], 0.34), "{blackman:?}");
    let bh = window_coefficients(SpecWindow::BlackmanHarris, 8);
    assert!(close(bh[0], 0.000_06) && close(bh[4], 1.0) && close(bh[2], 0.217_47), "{bh:?}");
    assert!(window_coefficients(SpecWindow::Rectangular, 8).iter().all(|w| *w == 1.0));
    // Symmetric about the middle (w[i] == w[n - i]) and empty for n = 0.
    for kind in SpecWindow::ALL.iter().copied() {
        let w = window_coefficients(kind, 64);
        assert!((1..64).all(|i| close(w[i], w[64 - i])), "{kind:?}");
        assert!(window_coefficients(kind, 0).is_empty());
    }
    // Hann is exactly what the display drew before windows were a choice.
    let old: Vec<f32> = (0..16).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / 16.0).cos()).collect();
    assert_eq!(window_coefficients(SpecWindow::Hann, 16), old);
}

#[test]
fn window_names_round_trip() {
    for kind in SpecWindow::ALL.iter().copied() {
        assert_eq!(SpecWindow::from_name(kind.name()), Some(kind));
    }
    assert_eq!(SpecWindow::from_name("kaiser"), None);
    assert_eq!(SpecWindow::from_name(""), None);
}

#[test]
fn decibels_map_onto_levels() {
    assert_eq!(db_to_level(-100.0, -100.0, 0.0), 0);
    assert_eq!(db_to_level(0.0, -100.0, 0.0), 255);
    assert_eq!(db_to_level(-50.0, -100.0, 0.0), 128);
    assert_eq!(db_to_level(-200.0, -100.0, 0.0), 0, "below the floor");
    assert_eq!(db_to_level(12.0, -100.0, 0.0), 255, "above the ceiling");
    assert_eq!(db_to_level(f32::NAN, -100.0, 0.0), 0);
    // A narrower range makes the same level louder: -30 dB of a 60 dB range is half scale.
    assert_eq!(db_to_level(-30.0, -60.0, 0.0), 128);
    assert_eq!(db_to_level(-30.0, -120.0, 0.0), 191);
    assert_eq!(db_to_level(-9.0, -9.0, -9.0), 0, "an empty range does not divide by zero");
}

#[test]
fn the_decibel_range_is_kept_in_bounds() {
    let p = SpectrogramParams::default();
    assert_eq!(p.range_db(), 100.0);
    let wide = p.with_range_db(160.0);
    assert_eq!((wide.floor_db, wide.ceil_db, wide.range_db()), (-160.0, 0.0, 160.0));
    assert_eq!(p.with_range_db(60.0).floor_db, -60.0);
    assert_eq!(p.with_range_db(5.0).range_db(), MIN_RANGE_DB);
    assert_eq!(p.with_range_db(1e9).range_db(), MAX_RANGE_DB);
    assert_eq!(p.with_range_db(f32::NAN), p);
}

#[test]
fn resolution_steps_stop_at_the_ends() {
    assert_eq!(step_fft_size(2048, 1), 4096);
    assert_eq!(step_fft_size(2048, -1), 1024);
    assert_eq!(step_fft_size(8192, 1), 8192);
    assert_eq!(step_fft_size(256, -1), 256);
    assert_eq!(step_fft_size(2048, 100), 8192);
    assert_eq!(step_fft_size(2048, -100), 256);
    assert_eq!(step_fft_size(3000, 0), 4096, "off the list: the next size up");
    assert_eq!(step_fft_size(usize::MAX, -1), 4096);
}

#[test]
fn the_window_changes_the_picture_and_the_range_the_levels() {
    let rate = 8_000;
    // Between two bins (31.25 Hz apart): a tone exactly on a bin does not leak in any window.
    let x = sine(1_015.0, 0.5, 8_000, rate);
    let leak = |window| {
        let p = SpectrogramParams { fft_size: 256, window, min_hz: 40.0, log_freq: false, ..SpectrogramParams::default() };
        let image = render(&x, rate, 4_000.0, 4_001.0, 1, 64, &p);
        image.iter().filter(|l| **l > 40).count()
    };
    // The rectangular window spreads a tone over more of the spectrum than a Blackman-Harris one.
    assert!(
        leak(SpecWindow::Rectangular) > leak(SpecWindow::BlackmanHarris),
        "{} {}",
        leak(SpecWindow::Rectangular),
        leak(SpecWindow::BlackmanHarris)
    );
    // A quiet tone (about -50 dBFS) is below a 40 dB range, dim in 60 and bright in 160.
    let quiet = sine(1_000.0, 0.003, 8_000, rate);
    let loudest = |range| {
        let p = SpectrogramParams { fft_size: 256, ..SpectrogramParams::default() }.with_range_db(range);
        render(&quiet, rate, 4_000.0, 4_001.0, 1, 64, &p).into_iter().max().unwrap_or(0)
    };
    assert_eq!(loudest(40.0), 0);
    assert!(loudest(60.0) > 0 && loudest(160.0) > loudest(60.0), "{} {}", loudest(60.0), loudest(160.0));
}
