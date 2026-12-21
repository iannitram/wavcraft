//! Zoomed-out transient preservation, grid-stable scrolling, and zoomed frequency-band alignment.

use crate::freq_axis::FreqAxis;

use super::*;

#[test]
fn a_short_tone_is_never_lost_by_zooming_out() {
    // Forty minutes at 8 kHz with a 32 ms window, fitted to the window: a column spans 37 to
    // 117 FFT windows and 1.2 to 3.8 seconds, the proportions of three hours at 48 kHz.
    let rate = 8_000;
    let frames = 40 * 60 * rate as usize;
    let p = SpectrogramParams { fft_size: 256, ..SpectrogramParams::default() };
    // One second of full-scale 3 kHz in quiet hiss. It sits where one FFT at the centre of
    // each column (the first version of this display) missed it at all four widths.
    let tone_at = 8_752_700;
    let mut x = noise(frames, 0.001);
    x[tone_at..tone_at + rate as usize].copy_from_slice(&sine(3_000.0, 1.0, rate as usize, rate));
    let rows = 128;
    let tone_row = (0..rows).find(|r| p.row_edge_hz(r + 1, rows, rate) <= 3_000.0).unwrap();
    for cols in [640, 960, 1280, 2048] {
        let image = render(&x, rate, 0.0, frames as f64, cols, rows, &p);
        let row = &image[tone_row * cols..(tone_row + 1) * cols];
        let tone_col = (tone_at + rate as usize / 2) * cols / frames;
        let hiss = row.iter().enumerate().filter(|(c, _)| c.abs_diff(tone_col) > 1).map(|(_, v)| *v).max().unwrap();
        assert!(row[tone_col] >= 250, "{cols} columns: the tone reads {} in column {tone_col}, the hiss up to {hiss}", row[tone_col]);
        assert!(hiss < 130, "{cols} columns: the hiss reads up to {hiss}, too close to the tone");
    }
}

#[test]
fn scrolling_moves_the_picture_without_changing_it() {
    // Hiss that swells and fades, so no two stretches of the file look alike.
    let rate = 8_000;
    let p = SpectrogramParams { fft_size: 256, ..SpectrogramParams::default() };
    let x: Vec<f32> = noise(2_000_000, 0.5).into_iter().enumerate().map(|(i, v)| v * (0.55 + 0.45 * (i as f32 / 9_000.0).sin())).collect();
    // A 1000 px window at 1200 frames per pixel, drawn at half resolution as the app does:
    // one pixel is half a column, and a column spans many FFT windows.
    let (per_px, width, rows) = (1_200.0, 1_000.0, 64);
    let picture = |start: f64| {
        let c = Columns::covering(start, start + per_px * width, per_px * 2.0, &p);
        assert!(c.start <= start && c.end >= start + per_px * width, "{c:?} covers the view from {start}");
        (c, render(&x, rate, c.start, c.end, c.cols, rows, &p))
    };
    let (a, before) = picture(300_000.0);
    let column = (a.end - a.start) / a.cols as f64;
    assert!(before.iter().any(|v| *v > 100), "there is something to see");
    for px in [1.0, 2.0, 3.0, 7.0, 40.0] {
        let (b, after) = picture(300_000.0 + px * per_px);
        assert_eq!((b.end - b.start) / b.cols as f64, column, "the same zoom has the same columns");
        // Column `c` of the scrolled picture and column `c + shift` of the first cover the
        // same frames, so they are the same column.
        let shift = (b.start - a.start) / column;
        assert_eq!(shift, shift.round(), "scrolled {px} px: columns stay on the file's grid");
        let shift = shift as usize;
        for c in 0..(a.cols - shift).min(b.cols) {
            for r in 0..rows {
                assert_eq!(after[r * b.cols + c], before[r * a.cols + c + shift], "scrolled {px} px: column {c}, row {r}");
            }
        }
    }
}

#[test]
fn a_zoomed_band_puts_the_tone_on_the_row_the_axis_maps_it_to() {
    let rate = 48_000;
    let x = sine(1_000.0, 1.0, 48_000, rate);
    for axis in [
        FreqAxis { min_hz: 900.0, max_hz: 1_100.0, log: false, partial: false },
        FreqAxis { min_hz: 500.0, max_hz: 2_000.0, log: true, partial: false },
        FreqAxis { min_hz: 0.0, max_hz: 3_000.0, log: false, partial: false },
    ] {
        let mut p = SpectrogramParams { fft_size: 8192, ..SpectrogramParams::default() };
        axis.apply_to(&mut p);
        let (cols, rows) = (8, 200);
        let image = render(&x, rate, 0.0, 48_000.0, cols, rows, &p);
        let r = brightest_row(&image, cols, rows, 4);
        let want = axis.row_of_hz(1_000.0, rows).unwrap();
        assert!(r.abs_diff(want) <= 3, "{axis:?}: brightest row {r}, the axis says {want}");
    }
    // A band that leaves the tone out shows none of it.
    let p = SpectrogramParams { fft_size: 8192, min_hz: 3_000.0, max_hz: 6_000.0, log_freq: false, ..SpectrogramParams::default() };
    assert!(render(&x, rate, 0.0, 48_000.0, 8, 64, &p).iter().all(|l| *l < 60));
}
