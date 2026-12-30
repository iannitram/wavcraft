//! Unit tests for log-mel spectrogram features and Slaney filterbank weights.

use super::*;

#[test]
fn a_window_is_3000_frames_of_80_bins() {
    let x: Vec<f32> = (0..WINDOW_SAMPLES).map(|i| ((i * 7919) % 1000) as f32 / 1000.0 - 0.5).collect();
    let m = log_mel(&x);
    assert_eq!(m.len(), MEL_FRAMES);
    assert_eq!(MEL_FRAMES, 3_000);
    assert_eq!(m[0].len(), N_MELS);
    assert_eq!(N_MELS, 80);
    assert!(m.iter().flatten().all(|v| v.is_finite()));
    // A shorter input is padded to 30 s: still 3000 frames.
    assert_eq!(log_mel(&x[..1_000]).len(), MEL_FRAMES);
}

/// Return the index of the highest-energy mel bin in `frame`.
fn peak_bin(frame: &[f32; N_MELS]) -> usize {
    let mut best = 0;
    for (i, v) in frame.iter().enumerate() {
        if *v > frame[best] {
            best = i;
        }
    }
    best
}

#[test]
fn a_1_khz_sine_peaks_in_mel_bin_26() {
    let x: Vec<f32> = (0..WINDOW_SAMPLES).map(|i| (0.5 * (2.0 * std::f64::consts::PI * 1_000.0 * i as f64 / 16_000.0).sin()) as f32).collect();
    let m = log_mel(&x);
    // Every frame but the first: frame 0 is centred on the reflection point of the padding,
    // where the mirrored sine has a kink that spreads its energy up into bin 27. Whisper's own
    // reflect padding does the same (checked against an independent reference of the
    // published formulas, which also peaks frame 0 in bin 27 and every other frame in 26).
    assert_eq!(peak_bin(&m[0]), 27, "frame 0 straddles the reflected start");
    for (t, frame) in m.iter().enumerate().skip(1) {
        assert_eq!(peak_bin(frame), 26, "frame {t}");
    }
    // The top of the scale is 4 below the floor plus 8: (max - 8 + 4) / 4 is 1 below the peak.
    let max = m.iter().flatten().fold(f32::MIN, |a, &b| a.max(b));
    let min = m.iter().flatten().fold(f32::MAX, |a, &b| a.min(b));
    assert!((max - min - 2.0).abs() < 1e-4, "the range is clamped to 8 decades: {min}..{max}");
}

#[test]
fn silence_is_the_floor_value() {
    let m = log_mel(&vec![0.0; WINDOW_SAMPLES]);
    assert_eq!(m.len(), MEL_FRAMES);
    // log10(1e-10) = -10, then (-10 + 4) / 4.
    assert!(m.iter().flatten().all(|v| *v == -1.5), "every bin equal");
}

#[test]
fn the_filterbank_follows_slaney() {
    assert!((hz_to_mel(1_000.0) - 15.0).abs() < 1e-12);
    assert!((hz_to_mel(500.0) - 7.5).abs() < 1e-12);
    assert!((mel_to_hz(hz_to_mel(6_000.0)) - 6_000.0).abs() < 1e-9);
    let bank = filterbank();
    assert_eq!(bank.len(), N_MELS);
    assert!(bank.iter().all(|row| row.len() == N_FFT / 2 + 1 && row.iter().all(|w| *w >= 0.0)));
    // Every filter but the lowest catches at least one FFT bin.
    assert!(bank.iter().skip(1).all(|row| row.iter().any(|w| *w > 0.0)));
    // Spot values, from the formulas worked independently: filter 26 at 1 kHz (FFT bin 25),
    // filter 0 at 40 Hz, and the top filter's peak.
    assert!((bank[26][25] - 0.022_114_217_267_094_387).abs() < 1e-12);
    assert!((bank[0][1] - 0.024_862_593_984_176_087).abs() < 1e-12);
    assert!((bank[79].iter().fold(0.0f64, |a, &b| a.max(b)) - 0.003_164_711_739_176_461).abs() < 1e-12);
}
