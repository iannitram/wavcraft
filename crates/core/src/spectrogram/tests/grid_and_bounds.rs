//! Level-table decibel accuracy, [`Columns`] file-grid quantization, and degenerate input bounds.

use crate::settings::SpecWindow;

use super::super::analysis::Analysis;
use super::*;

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
