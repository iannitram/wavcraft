//! Unit tests for spectrogram frequency axis mapping, zooming, panning, and ticks.

use crate::spectrogram::SpectrogramParams;

use super::*;

mod partial;

const RATE: u32 = 48_000;

/// Applies `axis` onto default spectrogram parameters for row-edge checks.
fn params(axis: FreqAxis) -> SpectrogramParams {
    let mut p = SpectrogramParams::default();
    axis.apply_to(&mut p);
    p
}

#[test]
fn a_row_holds_the_frequencies_between_its_edges_on_both_scales() {
    for axis in [
        FreqAxis { min_hz: 40.0, max_hz: 24_000.0, log: true, partial: false },
        FreqAxis { min_hz: 0.0, max_hz: 24_000.0, log: false, partial: false },
        FreqAxis { min_hz: 1_000.0, max_hz: 1_500.0, log: false, partial: false },
        FreqAxis { min_hz: 200.0, max_hz: 800.0, log: true, partial: false },
    ] {
        let p = params(axis);
        let rows = 97;
        for r in 0..rows {
            let (top, bottom) = (p.row_edge_hz(r, rows, RATE), p.row_edge_hz(r + 1, rows, RATE));
            let mid = if axis.log { (top * bottom).sqrt() } else { (top + bottom) / 2.0 };
            assert_eq!(axis.row_of_hz(mid, rows), Some(r), "{axis:?} row {r} between {bottom} and {top}");
        }
    }
}

#[test]
fn frequencies_outside_the_band_have_no_row() {
    let axis = FreqAxis { min_hz: 100.0, max_hz: 1_000.0, log: true, partial: false };
    assert_eq!(axis.row_of_hz(99.0, 50), None);
    assert_eq!(axis.row_of_hz(1_001.0, 50), None);
    assert_eq!(axis.row_of_hz(1_000.0, 50), Some(0));
    assert_eq!(axis.row_of_hz(100.0, 50), Some(49));
    assert_eq!(axis.row_of_hz(f32::NAN, 50), None);
    assert_eq!(axis.row_of_hz(500.0, 0), None);
}

#[test]
fn the_scales_place_the_middle_differently() {
    let lin = FreqAxis { min_hz: 0.0, max_hz: 20_000.0, log: false, partial: false };
    assert!((lin.hz_at_fraction(0.5) - 10_000.0).abs() < 1.0);
    let log = FreqAxis { min_hz: 20.0, max_hz: 20_000.0, log: true, partial: false };
    assert!((log.hz_at_fraction(0.5) - 632.46).abs() < 1.0, "geometric middle");
    for axis in [lin, log] {
        for t in [0.0, 0.1, 0.5, 0.97, 1.0] {
            assert!((axis.fraction_of_hz(axis.hz_at_fraction(t)) - t).abs() < 1e-4);
        }
    }
}

#[test]
fn zooming_keeps_the_frequency_under_the_pointer_in_place() {
    for log in [true, false] {
        let axis = FreqAxis { min_hz: if log { 100.0 } else { 1_000.0 }, max_hz: if log { 12_000.0 } else { 9_000.0 }, log, partial: false };
        for t in [0.0, 0.3, 0.5, 1.0] {
            let before = axis.hz_at_fraction(t);
            let zoomed = axis.zoom_at(0.5, t, RATE);
            let after = zoomed.hz_at_fraction(t);
            assert!((after - before).abs() <= before * 1e-3 + 0.5, "log={log} t={t}: {before} -> {after}");
            assert!((zoomed.max_hz - zoomed.min_hz) < (axis.max_hz - axis.min_hz));
        }
    }
}

#[test]
fn zooming_out_stops_at_the_whole_range_and_in_at_the_narrowest_band() {
    let axis = FreqAxis { min_hz: 500.0, max_hz: 2_000.0, log: true, partial: false };
    let out = axis.zoom_at(1e6, 0.5, RATE);
    assert_eq!((out.min_hz, out.max_hz), (MIN_LOG_HZ, 24_000.0));
    let lin = FreqAxis { min_hz: 500.0, max_hz: 2_000.0, log: false, partial: false }.zoom_at(1e6, 0.5, RATE);
    assert_eq!((lin.min_hz, lin.max_hz), (0.0, 24_000.0));
    let tight = axis.zoom_at(1e-9, 0.5, RATE);
    assert!((tight.max_hz / tight.min_hz - MIN_LOG_RATIO).abs() < 1e-3, "{tight:?}");
    let tight = FreqAxis { min_hz: 500.0, max_hz: 2_000.0, log: false, partial: false }.zoom_at(1e-9, 0.5, RATE);
    assert!((tight.max_hz - tight.min_hz - MIN_LINEAR_SPAN_HZ).abs() < 0.01, "{tight:?}");
}

#[test]
fn panning_keeps_the_size_and_stops_at_the_ends() {
    let axis = FreqAxis { min_hz: 1_000.0, max_hz: 3_000.0, log: false, partial: false };
    let up = axis.pan_by(0.5, RATE);
    assert_eq!((up.min_hz, up.max_hz), (2_000.0, 4_000.0));
    let down = axis.pan_by(-10.0, RATE);
    assert_eq!((down.min_hz, down.max_hz), (0.0, 2_000.0));
    let top = axis.pan_by(1e6, RATE);
    assert_eq!((top.min_hz, top.max_hz), (22_000.0, 24_000.0));
    let log = FreqAxis { min_hz: 100.0, max_hz: 400.0, log: true, partial: false };
    let up = log.pan_by(1.0, RATE);
    assert!((up.min_hz - 400.0).abs() < 0.5 && (up.max_hz - 1_600.0).abs() < 2.0, "a log pan moves by ratio: {up:?}");
    assert_eq!(log.pan_by(f32::NAN, RATE), log);
}

#[test]
fn a_band_is_made_usable_for_the_sample_rate() {
    let wild = FreqAxis { min_hz: f32::NAN, max_hz: f32::INFINITY, log: true, partial: false }.clamped(16_000);
    assert_eq!((wild.min_hz, wild.max_hz), (1.0, 8_000.0));
    let backwards = FreqAxis { min_hz: 9_000.0, max_hz: 100.0, log: false, partial: false }.clamped(48_000);
    assert!(backwards.min_hz < backwards.max_hz);
    let linear_low = FreqAxis { min_hz: 0.0, max_hz: 5_000.0, log: false, partial: false }.clamped(48_000);
    assert_eq!(linear_low.min_hz, 0.0, "a linear axis may start at 0 Hz");
    let to_log = linear_low.with_scale(true, 48_000);
    assert_eq!((to_log.min_hz, to_log.max_hz, to_log.log), (1.0, 5_000.0, true));
    assert_eq!(FreqAxis::full(true, 44_100).min_hz, 40.0);
    assert_eq!(FreqAxis::full(false, 44_100).max_hz, 22_050.0);
}

#[test]
fn linear_ticks_are_round_multiples_with_room_between() {
    let axis = FreqAxis { min_hz: 0.0, max_hz: 24_000.0, log: false, partial: false };
    let ticks = axis.ticks(300.0, 30.0);
    let hz: Vec<f32> = ticks.iter().map(|t| t.hz).collect();
    assert_eq!(hz.first(), Some(&0.0));
    assert!(hz.windows(2).all(|w| (w[1] - w[0] - 5_000.0).abs() < 1.0), "{hz:?}");
    assert!(ticks.iter().any(|t| t.label == "5 kHz") && ticks.iter().any(|t| t.label == "0 Hz"));
    let narrow = FreqAxis { min_hz: 1_000.0, max_hz: 1_100.0, log: false, partial: false }.ticks(200.0, 25.0);
    assert!(narrow.iter().all(|t| t.hz >= 1_000.0 && t.hz <= 1_100.0) && narrow.len() >= 3, "{narrow:?}");
    assert!(ticks.windows(2).all(|w| (w[1].t - w[0].t) * 300.0 >= 29.9));
}

#[test]
fn log_ticks_follow_the_decades_and_thin_out_when_short() {
    let axis = FreqAxis { min_hz: 20.0, max_hz: 20_000.0, log: true, partial: false };
    let tall: Vec<String> = axis.ticks(900.0, 22.0).into_iter().map(|t| t.label).collect();
    assert!(tall.contains(&"100 Hz".to_string()) && tall.contains(&"1 kHz".to_string()) && tall.contains(&"20 kHz".to_string()), "{tall:?}");
    let short = axis.ticks(120.0, 22.0);
    assert!(short.len() < tall.len());
    assert!(short.windows(2).all(|w| (w[1].t - w[0].t) * 120.0 >= 21.9), "{short:?}");
    assert!(FreqAxis { min_hz: 1.0, max_hz: 2.0, log: true, partial: false }.ticks(0.0, 10.0).is_empty());
}
