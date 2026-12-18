use crate::settings::SpecWindow;

use super::analysis::Analysis;
use super::*;

fn sine(hz: f32, amp: f32, frames: usize, rate: u32) -> Vec<f32> {
    (0..frames).map(|i| amp * (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin()).collect()
}

/// The row of column `c` with the highest level.
fn brightest_row(image: &[u8], cols: usize, rows: usize, c: usize) -> usize {
    (0..rows).max_by_key(|r| image[r * cols + c]).unwrap()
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
fn the_level_table_is_the_decibel_scale() {
    for p in [
        SpectrogramParams::default(),
        SpectrogramParams { fft_size: 256, floor_db: -72.5, ceil_db: -3.0, ..SpectrogramParams::default() },
        SpectrogramParams { floor_db: -300.0, ..SpectrogramParams::default() },
    ] {
        let analysis = Analysis::new(&p);
        let gain = 2.0 / analysis.window.iter().sum::<f32>();
        let scale = |peak: f32| {
            let db = 10.0 * (peak * gain * gain).max(1e-20).log10();
            (((db - p.floor_db) / (p.ceil_db - p.floor_db)).clamp(0.0, 1.0) * 255.0).round() as u8
        };
        assert!(analysis.steps.windows(2).all(|w| w[0] <= w[1]), "steps rise");
        // Every step and its neighbours, then a walk through the floats.
        let around = analysis.steps.iter().flat_map(|s| [s.to_bits().saturating_sub(1), s.to_bits(), s.to_bits() + 1]);
        for bits in around.chain((0..f32::INFINITY.to_bits()).step_by(104_729)).chain([0, f32::INFINITY.to_bits()]) {
            let peak = f32::from_bits(bits);
            assert_eq!(analysis.level(peak), scale(peak), "{peak:e} with {p:?}");
        }
    }
    // A scale that is not a number draws black, as before.
    let wild = Analysis::new(&SpectrogramParams { floor_db: f32::NAN, ..SpectrogramParams::default() });
    assert_eq!((wild.level(0.0), wild.level(1e9), wild.level(f32::INFINITY)), (0, 0, 0));
}

#[test]
fn columns_sit_on_a_grid_fixed_to_the_file() {
    let p = SpectrogramParams::default();
    // Zoomed out: 5000 frames per column becomes 5 hops of 1024, and the view is widened to whole columns.
    let c = Columns::covering(1_000_000.0, 2_000_000.0, 5_000.0, &p);
    assert_eq!(c, Columns { start: 998_400.0, end: 2_001_920.0, cols: 196 });
    assert_eq!((c.start % 5_120.0, (c.end - c.start) / c.cols as f64), (0.0, 5_120.0));
    // Zoomed in: the width asked for, counted from the start of the file.
    let c = Columns::covering(1_000.0, 2_000.0, 300.0, &p);
    assert_eq!(c, Columns { start: 900.0, end: 2_100.0, cols: 4 });
    assert_eq!(Columns::covering(0.0, 10.0, 0.25, &p), Columns { start: 0.0, end: 10.0, cols: 40 });
    // Nonsense has no columns, and nothing asks for more than `MAX_SIDE`.
    for (start, end, per_col) in
        [(0.0, 0.0, 1.0), (5.0, 1.0, 1.0), (0.0, 9.0, 0.0), (0.0, 9.0, -2.0), (f64::NAN, 9.0, 1.0), (0.0, f64::INFINITY, 1.0)]
    {
        assert_eq!(Columns::covering(start, end, per_col, &p).cols, 0, "{start} {end} {per_col}");
    }
    assert_eq!(Columns::covering(0.0, 9.0, f64::NAN, &p).cols, 0);
    assert_eq!(Columns::covering(0.0, 1e9, 1e-300, &p).cols, MAX_SIDE);
    assert_eq!(Columns::covering(1e300, 1e301, 1e-300, &p).cols, 0);
    assert_eq!(Columns::covering(0.0, 1e12, 1.0, &p).cols, MAX_SIDE);
}

#[test]
fn a_view_far_wider_than_the_file_costs_no_more_than_the_file() {
    // Each column spans 5e14 frames; only the FFTs that touch the tenth of a second of audio run.
    let x = sine(440.0, 0.5, 4_800, 48_000);
    let image = render(&x, 48_000, -1e15, 1e15, 4, 4, &SpectrogramParams::default());
    let column_max = |c: usize| (0..4).map(|r| image[r * 4 + c]).max().unwrap();
    assert_eq!((column_max(0), column_max(3)), (0, 0));
    assert!(column_max(2) > 200, "the audio is in the column that starts at frame 0");
    assert!(column_max(1) < column_max(2), "the column before it holds only the one FFT that leans into the file");
    assert_eq!(render(&x, 48_000, -f64::MAX, f64::MAX, 4, 4, &SpectrogramParams::default()), vec![0; 16]);
}

#[test]
fn odd_requests_render_blank_instead_of_failing() {
    let x = sine(440.0, 0.5, 4_800, 48_000);
    let p = SpectrogramParams::default();
    assert!(render(&x, 48_000, 0.0, 4_800.0, 0, 16, &p).is_empty());
    assert!(render(&x, 48_000, 0.0, 4_800.0, 16, 0, &p).is_empty());
    assert_eq!(render(&[], 48_000, 0.0, 4_800.0, 4, 4, &p), vec![0; 16]);
    assert_eq!(render(&x, 0, 0.0, 4_800.0, 4, 4, &p), vec![0; 16]);
    assert_eq!(render(&x, 48_000, f64::NAN, 4_800.0, 4, 4, &p), vec![0; 16]);
    assert_eq!(render(&x, 48_000, 100.0, 100.0, 4, 4, &p), vec![0; 16]);
    // Past the end of the file and before its start: silence.
    assert_eq!(render(&x, 48_000, 1e9, 1e9 + 100.0, 4, 4, &p), vec![0; 16]);
    assert_eq!(render(&x, 48_000, -1e9, -1e9 + 100.0, 4, 4, &p), vec![0; 16]);
    // NaN samples, absurd parameters and oversized requests are clamped, not trusted.
    let wild = SpectrogramParams {
        fft_size: usize::MAX,
        min_hz: f32::NAN,
        max_hz: f32::INFINITY,
        floor_db: 0.0,
        ceil_db: 0.0,
        log_freq: true,
        window: SpecWindow::Hann,
        partial_log: false,
    };
    let nan = vec![f32::NAN; 4_800];
    assert_eq!(render(&nan, 48_000, 0.0, 4_800.0, 4, 4, &wild), vec![0; 16]);
    assert_eq!(render(&x, 48_000, 0.0, 4_800.0, usize::MAX, 2, &p).len(), MAX_SIDE * 2);
}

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

#[test]
fn a_zoomed_band_puts_the_tone_on_the_row_the_axis_maps_it_to() {
    use crate::freq_axis::FreqAxis;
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
