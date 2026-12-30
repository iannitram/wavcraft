//! Unit tests for the partial-log frequency scale, scrolling, and label formatting.

use super::super::*;
use super::{RATE, params};

/// Constructs a partial-log frequency axis spanning `min_hz..=max_hz`.
fn partial(min_hz: f32, max_hz: f32) -> FreqAxis {
    FreqAxis { min_hz, max_hz, log: true, partial: true }
}

#[test]
fn the_partial_scale_is_linear_below_the_knee_and_log_above_it() {
    let axis = partial(0.0, 24_000.0);
    // Below the knee a Hz is a fixed height; above it equal ratios are.
    let h = |hz: f32| axis.fraction_of_hz(hz);
    assert!(((h(500.0) - h(250.0)) - (h(250.0) - h(0.0))).abs() < 1e-5, "linear below");
    assert!(((h(8_000.0) - h(4_000.0)) - (h(4_000.0) - h(2_000.0))).abs() < 1e-5, "log above");
    assert_eq!(h(0.0), 0.0);
    assert!((h(24_000.0) - 1.0).abs() < 1e-6);
    // No jump or kink at the knee: the heights just either side agree and so does the slope.
    let (a, b, k) = (h(999.0), h(1_001.0), h(1_000.0));
    assert!((k - a - (b - k)).abs() < 1e-5, "{a} {k} {b}");
    for t in [0.0, 0.02, 0.1, 0.5, 0.9, 1.0] {
        assert!((h(axis.hz_at_fraction(t)) - t).abs() < 1e-4, "t={t}");
    }
    // In between linear and full log: the same band's 1 kHz sits higher than linear, lower than full log.
    let lin = FreqAxis { min_hz: 0.0, max_hz: 24_000.0, log: false, partial: false };
    let full = FreqAxis { min_hz: 20.0, max_hz: 24_000.0, log: true, partial: false };
    assert!(lin.fraction_of_hz(1_000.0) < h(1_000.0) && h(1_000.0) < full.fraction_of_hz(1_000.0));
}

#[test]
fn rows_agree_with_the_partial_scale() {
    for axis in [partial(0.0, 24_000.0), partial(300.0, 6_000.0), partial(2_000.0, 12_000.0)] {
        let p = params(axis);
        let rows = 120;
        for r in 0..rows {
            let (top, bottom) = (p.row_edge_hz(r, rows, RATE), p.row_edge_hz(r + 1, rows, RATE));
            assert!(top > bottom, "{axis:?} row {r}");
            let mid = axis.hz_at_fraction(1.0 - (r as f32 + 0.5) / rows as f32);
            assert_eq!(axis.row_of_hz(mid, rows), Some(r), "{axis:?} row {r} between {bottom} and {top}");
        }
    }
}

#[test]
fn each_mode_puts_the_same_tone_on_its_own_row() {
    let rows = 200;
    let row = |scale: Scale| FreqAxis::full_scale(scale, RATE).row_of_hz(2_000.0, rows).unwrap();
    let (lin, part, full) = (row(Scale::Linear), row(Scale::LogPartial), row(Scale::LogFull));
    assert!(lin > part && part > full, "higher rows are smaller: lin {lin}, partial {part}, full {full}");
    assert_eq!(FreqAxis::full_scale(Scale::LogPartial, RATE).min_hz, 0.0);
    assert_eq!(FreqAxis::full_scale(Scale::LogFull, RATE).min_hz, DEFAULT_LOG_MIN_HZ);
}

#[test]
fn scales_have_words_and_a_switch_keeps_the_band() {
    for scale in [Scale::Linear, Scale::LogPartial, Scale::LogFull] {
        assert_eq!(Scale::parse(scale.word()), Some(scale));
    }
    assert_eq!(Scale::parse("log_full"), Some(Scale::LogFull));
    assert_eq!(Scale::parse("bogus"), None);
    let band = FreqAxis { min_hz: 200.0, max_hz: 5_000.0, log: false, partial: false };
    let p = band.with_scale_kind(Scale::LogPartial, RATE);
    assert_eq!((p.min_hz, p.max_hz, p.scale()), (200.0, 5_000.0, Scale::LogPartial));
    let full = band.with_scale_kind(Scale::LogFull, RATE);
    assert_eq!((full.min_hz, full.max_hz, full.scale()), (200.0, 5_000.0, Scale::LogFull));
    assert_eq!(FreqAxis::from_params(&params(p)), p);
    assert_eq!(FreqAxis::from_params(&params(full)), full);
}

#[test]
fn partial_zoom_pan_and_limits() {
    let axis = partial(0.0, 24_000.0);
    let out = partial(300.0, 3_000.0).zoom_at(1e6, 0.5, RATE);
    assert_eq!((out.min_hz, out.max_hz), (0.0, 24_000.0));
    let zoomed = partial(0.0, 24_000.0).zoom_at(0.25, 0.5, RATE);
    let before = axis.hz_at_fraction(0.5);
    assert!((zoomed.hz_at_fraction(0.5) - before).abs() < before * 1e-3, "anchor stays");
    let panned = zoomed.pan_by(-10.0, RATE);
    assert_eq!(panned.min_hz, 0.0);
    let tight = partial(0.0, 24_000.0).zoom_at(1e-9, 0.5, RATE);
    assert!(tight.max_hz > tight.min_hz);
}

#[test]
fn scrolling_to_a_frequency_moves_the_low_edge_and_keeps_the_height() {
    for axis in [
        FreqAxis { min_hz: 500.0, max_hz: 2_000.0, log: false, partial: false },
        FreqAxis { min_hz: 500.0, max_hz: 2_000.0, log: true, partial: false },
        partial(500.0, 4_000.0),
    ] {
        let span_before = axis.fraction_of_hz(axis.max_hz) - axis.fraction_of_hz(axis.min_hz);
        let moved = axis.scroll_to(1_200.0, RATE);
        assert!((moved.min_hz - 1_200.0).abs() < 0.5, "{axis:?} -> {moved:?}");
        assert_eq!(moved.scale(), axis.scale());
        // The height of the band on its own scale is unchanged: panning back lands where it was.
        let back = moved.scroll_to(axis.min_hz, RATE);
        assert!((back.max_hz - axis.max_hz).abs() < axis.max_hz * 1e-3, "{axis:?} {back:?}");
        let _ = span_before;
        let top = axis.scroll_to(1e9, RATE);
        assert!((top.max_hz - 24_000.0).abs() < 1.0, "stops at Nyquist: {top:?}");
        let bottom = axis.scroll_to(-5.0, RATE);
        assert!(bottom.min_hz <= 1.0, "stops at the floor: {bottom:?}");
        assert_eq!(axis.scroll_to(f32::NAN, RATE), axis.clamped(RATE));
    }
}

#[test]
fn partial_ticks_are_even_below_the_knee_and_by_decade_above() {
    let axis = partial(0.0, 24_000.0);
    let ticks = axis.ticks(400.0, 24.0);
    let hz: Vec<f32> = ticks.iter().map(|t| t.hz).collect();
    assert!(ticks.windows(2).all(|w| (w[1].t - w[0].t) * 400.0 >= 23.9), "room between: {hz:?}");
    assert!(ticks.iter().any(|t| t.label == "0 Hz"), "{hz:?}");
    assert!(ticks.iter().any(|t| t.label == "1 kHz"), "{hz:?}");
    assert!(ticks.iter().any(|t| t.label == "10 kHz") && ticks.iter().any(|t| t.hz > 1_000.0 && t.hz < 24_000.0), "{hz:?}");
    let below: Vec<f32> = hz.iter().copied().filter(|h| *h < 1_000.0).collect();
    assert!(below.len() >= 2 && below.windows(3).all(|w| ((w[2] - w[1]) - (w[1] - w[0])).abs() < 1e-3), "even steps below the knee: {below:?}");
    assert!(ticks.iter().all(|t| (0.0..=1.0).contains(&t.t)));
    // A band wholly under or over the knee uses one rule.
    assert!(partial(100.0, 800.0).ticks(300.0, 25.0).iter().all(|t| t.hz >= 100.0 && t.hz <= 800.0));
    assert!(partial(2_000.0, 20_000.0).ticks(300.0, 25.0).iter().any(|t| t.label == "10 kHz"));
}

#[test]
fn labels_fit_both_scales_across_the_whole_range() {
    for axis in [
        FreqAxis { min_hz: 20.0, max_hz: 20_000.0, log: true, partial: false },
        FreqAxis { min_hz: 0.0, max_hz: 20_000.0, log: false, partial: false },
        partial(0.0, 20_000.0),
    ] {
        for ticks in [axis.ticks(200.0, 20.0), axis.ticks(900.0, 20.0)] {
            assert!(!ticks.is_empty());
            assert!(ticks.iter().all(|t| t.label.ends_with(" Hz") || t.label.ends_with(" kHz")));
            assert!(ticks.iter().all(|t| (t.hz < 1_000.0) == t.label.ends_with(" Hz")), "Hz below 1000, kHz from it");
        }
    }
}

#[test]
fn hertz_read_as_hz_or_khz() {
    assert_eq!(format_hz(440.0), "440 Hz");
    assert_eq!(format_hz(12.5), "12.5 Hz");
    assert_eq!(format_hz(0.0), "0 Hz");
    assert_eq!(format_hz(1_000.0), "1 kHz");
    assert_eq!(format_hz(1_500.0), "1.5 kHz");
    assert_eq!(format_hz(22_050.0), "22.05 kHz");
    assert_eq!(format_hz(20_000.0), "20 kHz");
}
