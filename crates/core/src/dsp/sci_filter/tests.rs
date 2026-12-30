//! Unit tests for scientific filter design and magnitude responses.

use super::{BiquadSection, FilterFamily, ResponseType, SciFilterError, bessel_poles, design_filter, magnitude_response_db, process_filter};

/// Assert that `actual` is within `tolerance` of `expected`.
fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!((actual - expected).abs() <= tolerance, "{actual} != {expected}");
}

/// Design a standard 1 kHz / 48 kHz test filter with 1 dB passband ripple and 40 dB stopband attenuation.
fn filter(family: FilterFamily, response: ResponseType, order: usize) -> Vec<BiquadSection> {
    design_filter(family, response, order, 1000.0, 48000.0, 1.0, 40.0).unwrap_or_default()
}

#[test]
fn butterworth_lowpass_minus_3db_at_cutoff_n2() {
    assert_close(magnitude_response_db(&filter(FilterFamily::Butterworth, ResponseType::Lowpass, 2), 1000.0, 48000.0), -3.0103, 0.02);
}
#[test]
fn butterworth_lowpass_minus_3db_at_cutoff_n4() {
    assert_close(magnitude_response_db(&filter(FilterFamily::Butterworth, ResponseType::Lowpass, 4), 1000.0, 48000.0), -3.0103, 0.02);
}
#[test]
fn butterworth_lowpass_n2_at_twice_cutoff() {
    assert_close(magnitude_response_db(&filter(FilterFamily::Butterworth, ResponseType::Lowpass, 2), 2000.0, 48000.0), -12.304, 0.15);
}
#[test]
fn butterworth_lowpass_n4_at_twice_cutoff() {
    assert_close(magnitude_response_db(&filter(FilterFamily::Butterworth, ResponseType::Lowpass, 4), 2000.0, 48000.0), -24.099, 0.20);
}
#[test]
#[allow(clippy::approx_constant)]
fn butterworth_n2_section_q() {
    let s = filter(FilterFamily::Butterworth, ResponseType::Lowpass, 2);
    assert_close(s[0].q, 0.70711, 1e-4);
}
#[test]
fn butterworth_n4_section_qs() {
    let s = filter(FilterFamily::Butterworth, ResponseType::Lowpass, 4);
    assert_close(s[0].q, 0.54120, 1e-4);
    assert_close(s[1].q, 1.30656, 1e-4);
}
#[test]
fn butterworth_lowpass_dc_gain_unity() {
    assert_close(magnitude_response_db(&filter(FilterFamily::Butterworth, ResponseType::Lowpass, 2), 0.0, 48000.0), 0.0, 0.02);
}
#[test]
fn butterworth_highpass_minus_3db_at_cutoff_n2() {
    assert_close(magnitude_response_db(&filter(FilterFamily::Butterworth, ResponseType::Highpass, 2), 1000.0, 48000.0), -3.0103, 0.02);
}
#[test]
fn butterworth_highpass_nyquist_gain_near_zero_db() {
    assert_close(magnitude_response_db(&filter(FilterFamily::Butterworth, ResponseType::Highpass, 2), 23999.0, 48000.0), 0.0, 0.05);
}
#[test]
fn chebyshev1_gain_at_cutoff_minus_ripple() {
    assert_close(magnitude_response_db(&filter(FilterFamily::ChebyshevI, ResponseType::Lowpass, 2), 1000.0, 48000.0), -1.0, 0.02);
}
#[test]
fn chebyshev1_even_order_dc_gain() {
    assert_close(magnitude_response_db(&filter(FilterFamily::ChebyshevI, ResponseType::Lowpass, 2), 0.0, 48000.0), -1.0, 0.02);
}
#[test]
fn chebyshev1_odd_order_dc_gain() {
    assert_close(magnitude_response_db(&filter(FilterFamily::ChebyshevI, ResponseType::Lowpass, 3), 0.0, 48000.0), 0.0, 0.02);
}
#[test]
fn chebyshev1_passband_ripple_bounded() {
    let s = filter(FilterFamily::ChebyshevI, ResponseType::Lowpass, 4);
    for i in 0..=100 {
        let db = magnitude_response_db(&s, i as f64 * 10.0, 48000.0);
        assert!((-1.05..=0.02).contains(&db));
    }
}
#[test]
fn chebyshev2_stopband_ripple_bounded() {
    let s = filter(FilterFamily::ChebyshevII, ResponseType::Lowpass, 4);
    assert!(magnitude_response_db(&s, 5000.0, 48000.0) < -20.0);
}
#[test]
fn bessel_n2_prototype_denominator() {
    let poles = bessel_poles(2).unwrap_or(&[]);
    let pole = poles[0];
    assert_close(-2.0 * pole.re, 3.0, 0.02);
    assert_close(pole.re * pole.re + pole.im * pole.im, 3.0, 0.02);
}

#[path = "tests/cases.rs"]
mod cases;
