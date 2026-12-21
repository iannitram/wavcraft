//! Unit tests for spectrogram rendering, time-frequency columns, windows, and overviews.

mod grid_and_bounds;
mod overview;
mod params_and_windows;
mod zoom_and_bands;

use super::*;

/// Synthesizes a sine wave at `hz` and amplitude `amp` for `frames` samples at `rate` Hz.
fn sine(hz: f32, amp: f32, frames: usize, rate: u32) -> Vec<f32> {
    (0..frames).map(|i| amp * (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin()).collect()
}

/// The row of column `c` with the highest level.
fn brightest_row(image: &[u8], cols: usize, rows: usize, c: usize) -> usize {
    (0..rows).max_by_key(|r| image[r * cols + c]).unwrap()
}

/// Steady hiss between `-amp` and `amp`, the same every run.
fn noise(frames: usize, amp: f32) -> Vec<f32> {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    (0..frames)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            ((state >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 2.0 * amp
        })
        .collect()
}

/// Hiss that swells and fades with a few short tones in it, so no two stretches look alike.
fn busy(frames: usize, rate: u32) -> Vec<f32> {
    let mut x: Vec<f32> = noise(frames, 0.3).into_iter().enumerate().map(|(i, v)| v * (0.55 + 0.45 * (i as f32 / 9_000.0).sin())).collect();
    for (k, at) in (frames / 7..frames).step_by(frames / 5).enumerate() {
        let tone = sine(500.0 + 700.0 * k as f32, 0.9, 900, rate);
        x[at..at + 900].copy_from_slice(&tone);
    }
    x
}

#[test]
fn a_full_scale_sine_is_a_bright_line_at_its_frequency() {
    let rate = 48_000;
    let x = sine(1_000.0, 1.0, 48_000, rate);
    for log_freq in [true, false] {
        let p = SpectrogramParams { log_freq, ..SpectrogramParams::default() };
        let (cols, rows) = (32, 256);
        let image = render(&x, rate, 0.0, 48_000.0, cols, rows, &p);
        assert_eq!(image.len(), cols * rows);
        let r = brightest_row(&image, cols, rows, 16);
        let (top, bottom) = (p.row_edge_hz(r, rows, rate), p.row_edge_hz(r + 1, rows, rate));
        // The row holding the peak contains 1 kHz, give or take one FFT bin (23 Hz).
        assert!(bottom - 24.0 <= 1_000.0 && 1_000.0 <= top + 24.0, "log {log_freq}: row {r} covers {bottom}..{top} Hz");
        assert!(image[r * cols + 16] >= 252, "0 dBFS should be near white, got {}", image[r * cols + 16]);
        // Far from the tone it is dark.
        assert!(image[cols + 16] < 40, "top rows should be quiet, got {}", image[cols + 16]);
    }
}

#[test]
fn levels_follow_decibels() {
    let rate = 48_000;
    let p = SpectrogramParams::default();
    let image = render(&sine(2_000.0, 0.1, 48_000, rate), rate, 0.0, 48_000.0, 8, 128, &p);
    let r = brightest_row(&image, 8, 128, 4);
    // -20 dBFS on a -100..0 dB scale is 80% of 255 = 204.
    assert!((i32::from(image[r * 8 + 4]) - 204).abs() <= 3, "{}", image[r * 8 + 4]);
    assert!(render(&vec![0.0; 48_000], rate, 0.0, 48_000.0, 8, 128, &p).iter().all(|v| *v == 0), "silence is black");
}

#[test]
fn columns_show_their_own_moment_in_time() {
    let rate = 48_000;
    let mut x = vec![0.0; 48_000];
    x.extend(sine(4_000.0, 0.5, 48_000, rate));
    let (cols, rows) = (10, 64);
    let image = render(&x, rate, 0.0, 96_000.0, cols, rows, &SpectrogramParams::default());
    let column_max = |c: usize| (0..rows).map(|r| image[r * cols + c]).max().unwrap();
    assert!(column_max(1) == 0 && column_max(3) == 0, "the first second is silent");
    assert!(column_max(6) > 200 && column_max(8) > 200, "the second holds the tone");
    // Zooming into the tone alone shows it in every column, including the edges that lean
    // on audio outside the view.
    let zoomed = render(&x, rate, 60_000.0, 61_000.0, 4, rows, &SpectrogramParams::default());
    assert!((0..4).all(|c| (0..rows).map(|r| zoomed[r * 4 + c]).max().unwrap() > 200));
}
