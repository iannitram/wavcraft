//! Unit tests for frequency band split planning.

use super::*;

fn approx(actual: f32, expected: f32) {
    assert!((actual - expected).abs() <= 0.01, "{actual} != {expected}");
}

fn approx_all(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?}");
    for (a, e) in actual.iter().zip(expected) {
        approx(*a, *e);
    }
}

#[test]
fn crossovers_are_evenly_spaced_on_a_log_axis() {
    approx_all(&crossover_points(4, 100.0, 6400.0).unwrap_or_default(), &[282.8427, 800.0, 2262.7417]);
    approx_all(&crossover_points(2, 100.0, 10_000.0).unwrap_or_default(), &[1000.0]);
    approx_all(&crossover_points(3, 20.0, 20_000.0).unwrap_or_default(), &[200.0, 2000.0]);
}

#[test]
fn eight_bands_give_seven_octave_spaced_crossovers() {
    approx_all(&crossover_points(8, 50.0, 12_800.0).unwrap_or_default(), &[100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0]);
}

#[test]
fn crossovers_refuse_a_bad_band_count() {
    let msg = Err("a band split needs 2 to 8 bands".to_string());
    assert_eq!(crossover_points(0, 100.0, 1000.0), msg);
    assert_eq!(crossover_points(1, 100.0, 1000.0), msg);
    assert_eq!(crossover_points(9, 100.0, 1000.0), msg);
    assert_eq!(crossover_points(1, 0.0, 0.0), msg);
}

#[test]
fn crossovers_refuse_a_bad_range() {
    let msg = Err("the crossover range must be finite, above 0 Hz, with low below high".to_string());
    assert_eq!(crossover_points(4, 0.0, 1000.0), msg);
    assert_eq!(crossover_points(4, -5.0, 1000.0), msg);
    assert_eq!(crossover_points(4, 1000.0, 1000.0), msg);
    assert_eq!(crossover_points(4, 1000.0, 100.0), msg);
    assert_eq!(crossover_points(4, f32::NAN, 1000.0), msg);
    assert_eq!(crossover_points(4, 100.0, f32::INFINITY), msg);
}

#[test]
fn the_plan_runs_from_zero_to_half_the_sample_rate() {
    let plan = band_plan(4, 100.0, 6400.0, 48_000).unwrap_or_default();
    assert_eq!(plan.len(), 4);
    approx(plan[0].low_hz, 0.0);
    approx(plan[0].high_hz, 282.8427);
    approx(plan[1].low_hz, 282.8427);
    approx(plan[1].high_hz, 800.0);
    approx(plan[2].low_hz, 800.0);
    approx(plan[2].high_hz, 2262.7417);
    approx(plan[3].low_hz, 2262.7417);
    approx(plan[3].high_hz, 24_000.0);
}

#[test]
fn every_split_has_touching_bands() {
    for bands in MIN_BANDS..=MAX_BANDS {
        let plan = band_plan(bands, 80.0, 8000.0, 44_100).unwrap_or_default();
        assert_eq!(plan.len(), bands);
        assert_eq!(plan[0].low_hz, 0.0);
        assert_eq!(plan[bands - 1].high_hz, 22_050.0);
        for pair in plan.windows(2) {
            assert_eq!(pair[0].high_hz, pair[1].low_hz);
        }
    }
}

#[test]
fn the_plan_refuses_a_bad_rate_or_a_range_above_half_of_it() {
    assert_eq!(band_plan(4, 100.0, 6400.0, 0), Err("the sample rate must be above 0".to_string()));
    let msg = Err("the crossover range must end below half the sample rate".to_string());
    assert_eq!(band_plan(4, 100.0, 24_000.0, 48_000), msg);
    assert_eq!(band_plan(4, 100.0, 30_000.0, 48_000), msg);
    assert!(band_plan(4, 100.0, 23_999.0, 48_000).is_ok());
    assert_eq!(band_plan(9, 100.0, 6400.0, 0), Err("a band split needs 2 to 8 bands".to_string()));
    assert_eq!(band_plan(4, 0.0, 6400.0, 0), Err("the crossover range must be finite, above 0 Hz, with low below high".to_string()));
}

#[test]
fn a_band_holds_its_low_edge_but_not_its_high_edge() {
    let band = Band { low_hz: 100.0, high_hz: 200.0 };
    assert!(band.contains(100.0));
    assert!(band.contains(199.99));
    assert!(!band.contains(200.0));
    assert!(!band.contains(99.99));
    assert!(!band.contains(f32::NAN));
}

#[test]
fn band_index_finds_the_band_of_a_frequency() {
    let plan = band_plan(4, 100.0, 6400.0, 48_000).unwrap_or_default();
    assert_eq!(band_index(&plan, 0.0), Some(0));
    assert_eq!(band_index(&plan, plan[1].low_hz), Some(1));
    assert_eq!(band_index(&plan, 799.0), Some(1));
    assert_eq!(band_index(&plan, 800.0), Some(2));
    assert_eq!(band_index(&plan, 5000.0), Some(3));
}

#[test]
fn band_index_includes_half_the_sample_rate_and_refuses_the_rest() {
    let plan = band_plan(4, 100.0, 6400.0, 48_000).unwrap_or_default();
    assert_eq!(band_index(&plan, 24_000.0), Some(3));
    assert_eq!(band_index(&plan, 24_000.5), None);
    assert_eq!(band_index(&plan, -1.0), None);
    assert_eq!(band_index(&plan, f32::NAN), None);
    assert_eq!(band_index(&[], 100.0), None);
}
