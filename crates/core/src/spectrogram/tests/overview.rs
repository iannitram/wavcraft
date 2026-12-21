//! Spectrogram [`Overview`] equivalence, parameter matching, and multi-band reuse tests.

use crate::settings::SpecWindow;

use super::*;

#[test]
fn an_overview_draws_the_same_picture_as_the_audio() {
    let rate = 8_000;
    // A block is 16 hops of 128 frames. The file ends 1,691 frames into a block.
    let block = BLOCK_HOPS * 128;
    let frames = 300 * block + 1_691;
    let x = busy(frames, rate);
    for (log_freq, rows) in [(true, 96), (false, 41)] {
        let p = SpectrogramParams { fft_size: 256, log_freq, ..SpectrogramParams::default() };
        let overview = Overview::build(&x, &p);
        assert_eq!(overview.bytes(), 300 * 129, "whole blocks only, one byte per bin");
        let same = |what: &str, c: Columns| {
            let live = render(&x, rate, c.start, c.end, c.cols, rows, &p);
            assert!(live.iter().any(|v| *v > 100), "{what}: there is something to see");
            let read = render_columns(&x, rate, c, rows, &p, Some(&overview));
            let differ = live.iter().zip(&read).filter(|(a, b)| a != b).count();
            assert_eq!(differ, 0, "{what}, log {log_freq}: {differ} of {} levels differ", live.len());
        };
        // The whole file fitted to four widths, as the cost example asks for it: columns that
        // are not a whole number of hops.
        for cols in [3, 37, 150, 640] {
            same(&format!("fitted to {cols} columns"), Columns { start: 0.0, end: frames as f64, cols });
        }
        // As the window asks: columns of whole hops on the file's grid, from under one block
        // to many, in views that start and end part-way through a block.
        for hops in [10.0, 16.0, 23.0, 32.0, 39.0, 1_000.0] {
            let per_col = hops * 128.0;
            for start in [0.0, 1_000.0, 2.5 * block as f64, 131.0 * block as f64 + 777.0] {
                let c = Columns::covering(start, (start + 500.0 * per_col).min(frames as f64), per_col, &p);
                same(&format!("{per_col} frames a column from {start}"), c);
            }
        }
        // A view that begins before the file and ends after it.
        same("wider than the file", Columns { start: -3.3 * block as f64, end: frames as f64 + 5.1 * block as f64, cols: 61 });
        same("far wider than the file", Columns { start: -1e12, end: 1e12, cols: 2_000 });
    }
}

#[test]
fn far_views_are_read_from_the_overview_and_near_ones_are_not() {
    let rate = 8_000;
    let p = SpectrogramParams { fft_size: 256, ..SpectrogramParams::default() };
    let (frames, rows) = (200 * BLOCK_HOPS * 128, 32);
    let silence = vec![0.0; frames];
    // An overview of other audio of the same length: wrong on purpose, to see where it is read.
    let loud = Overview::build(&noise(frames, 0.5), &p);
    let far = Columns { start: 0.0, end: frames as f64, cols: 50 };
    assert!(render_columns(&silence, rate, far, rows, &p, Some(&loud)).iter().all(|v| *v > 100), "four blocks a column: read");
    let near = Columns { start: 0.0, end: frames as f64 / 10.0, cols: 40 };
    assert!(render_columns(&silence, rate, near, rows, &p, Some(&loud)).iter().all(|v| *v == 0), "half a block a column: analysed");
    // Built for another FFT length, dB scale or file length, it is not used at all.
    for other in [
        SpectrogramParams { fft_size: 512, ..p },
        SpectrogramParams { floor_db: -90.0, ..p },
        SpectrogramParams { ceil_db: -6.0, ..p },
        SpectrogramParams { window: SpecWindow::Blackman, ..p },
    ] {
        assert!(render_columns(&silence, rate, far, rows, &other, Some(&loud)).iter().all(|v| *v == 0), "{other:?}");
    }
    assert!(render_columns(&silence[..frames - 1], rate, far, rows, &p, Some(&loud)).iter().all(|v| *v == 0));
    // The frequency axis and the picture's height are not part of it.
    let linear = SpectrogramParams { log_freq: false, min_hz: 300.0, ..p };
    assert!(render_columns(&silence, rate, far, 7, &linear, Some(&loud)).iter().all(|v| *v > 100));
    // Nothing to analyse, nothing kept.
    assert_eq!(Overview::build(&[], &p).bytes(), 0);
    assert_eq!(Overview::build(&silence[..1_000], &p).bytes(), 0);
}

#[test]
fn one_overview_serves_every_band_with_the_same_picture_as_the_audio() {
    let rate = 8_000;
    let block = BLOCK_HOPS * 128;
    let frames = 120 * block + 391;
    let x = busy(frames, rate);
    let p = SpectrogramParams { fft_size: 256, ..SpectrogramParams::default() };
    let overview = Overview::build(&x, &p);
    for (min_hz, max_hz, log_freq) in [(40.0, 4_000.0, true), (300.0, 900.0, true), (0.0, 1_000.0, false), (1_200.0, 1_500.0, false)] {
        let q = SpectrogramParams { min_hz, max_hz, log_freq, ..p };
        let c = Columns::covering(0.0, frames as f64, 40.0 * 128.0, &q);
        let live = render(&x, rate, c.start, c.end, c.cols, 60, &q);
        let read = render_columns(&x, rate, c, 60, &q, Some(&overview));
        assert!(live.iter().any(|v| *v > 100), "band {min_hz}-{max_hz}: something to see");
        assert_eq!(live, read, "band {min_hz}-{max_hz} log {log_freq}");
    }
}
