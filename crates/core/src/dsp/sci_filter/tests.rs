use super::{BiquadSection, FilterFamily, ResponseType, SciFilterError, bessel_poles, design_filter, magnitude_response_db, process_filter};

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!((actual - expected).abs() <= tolerance, "{actual} != {expected}");
}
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
#[test]
fn invalid_sample_rate_does_not_panic() {
    assert!(design_filter(FilterFamily::Butterworth, ResponseType::Lowpass, 2, 1000.0, f64::NAN, 1.0, 40.0).unwrap_or_default().is_empty());
}
#[test]
fn invalid_cutoff_does_not_panic() {
    assert!(design_filter(FilterFamily::Butterworth, ResponseType::Lowpass, 2, 0.0, 48000.0, 1.0, 40.0).unwrap_or_default().is_empty());
}
#[test]
fn order_zero_returns_input() {
    let input = [0.2, -0.4];
    assert_eq!(process_filter(&input, &filter(FilterFamily::Butterworth, ResponseType::Lowpass, 0)), input);
}
#[test]
fn impulse_response_decays() {
    let mut input = vec![0.0; 256];
    input[0] = 1.0;
    let output = process_filter(&input, &filter(FilterFamily::Butterworth, ResponseType::Lowpass, 4));
    assert!(output[255].abs() < output[0].abs());
}
#[test]
fn zero_length_input_is_empty() {
    assert!(process_filter(&[], &filter(FilterFamily::Butterworth, ResponseType::Lowpass, 2)).is_empty());
}
#[test]
fn bounded_input_bounded_output() {
    let input = vec![1.0; 256];
    let output = process_filter(&input, &filter(FilterFamily::Butterworth, ResponseType::Lowpass, 4));
    assert!(output.iter().all(|sample| sample.abs() <= 2.0));
}
#[test]
fn output_has_no_nan() {
    let output = process_filter(&[f32::NAN, 0.5, f32::INFINITY], &filter(FilterFamily::Butterworth, ResponseType::Lowpass, 2));
    assert!(output.iter().all(|sample| sample.is_finite()));
}
#[test]
fn bessel_orders_5_to_8_have_one_section_per_conjugate_pair_and_real_pole() {
    for order in 5..=8 {
        let sections = filter(FilterFamily::Bessel, ResponseType::Lowpass, order);
        assert_eq!(sections.len(), order.div_ceil(2));
    }
}
#[test]
fn bessel_orders_5_to_8_have_unity_dc_gain() {
    for order in 5..=8 {
        let sections = filter(FilterFamily::Bessel, ResponseType::Lowpass, order);
        assert!(!sections.is_empty());
        assert_close(magnitude_response_db(&sections, 0.0, 48000.0), 0.0, 0.005);
    }
}
#[test]
fn bessel_orders_5_to_8_magnitude_matches_reference() {
    // (order, dB at 500/1000/2000 Hz for fc 1000 Hz at fs 48000 Hz, dB at 2500/5000/10000 Hz for fc 5000 Hz at fs 44100 Hz)
    let cases: [(usize, [f64; 3], [f64; 3]); 4] = [
        (5, [-0.120619, -0.486501, -2.019258], [-0.113158, -0.486501, -2.737011]),
        (6, [-0.098616, -0.396843, -1.628028], [-0.092520, -0.396843, -2.192142]),
        (7, [-0.083412, -0.335254, -1.367816], [-0.078258, -0.335254, -1.836462]),
        (8, [-0.072274, -0.290278, -1.180635], [-0.067809, -0.290278, -1.582734]),
    ];
    for (order, low, high) in cases {
        let low_sections = design_filter(FilterFamily::Bessel, ResponseType::Lowpass, order, 1000.0, 48000.0, 1.0, 40.0).unwrap_or_default();
        for (freq, expected) in [500.0, 1000.0, 2000.0].into_iter().zip(low) {
            assert_close(magnitude_response_db(&low_sections, freq, 48000.0), expected, 0.005);
        }
        let high_sections = design_filter(FilterFamily::Bessel, ResponseType::Lowpass, order, 5000.0, 44100.0, 1.0, 40.0).unwrap_or_default();
        for (freq, expected) in [2500.0, 5000.0, 10000.0].into_iter().zip(high) {
            assert_close(magnitude_response_db(&high_sections, freq, 44100.0), expected, 0.005);
        }
    }
}
#[test]
fn bessel_order_1_is_single_real_pole_at_minus_one() {
    let poles = bessel_poles(1).unwrap_or(&[]);
    assert_eq!(poles.len(), 1);
    assert_close(poles[0].re, -1.0, 1e-12);
    assert_close(poles[0].im, 0.0, 1e-12);
}
#[test]
fn bessel_order_1_magnitude_matches_reference() {
    // |H(jW)| = 1/sqrt(1+W^2), W = tan(pi f/fs) / tan(pi fc/fs). Expected dB computed independently in python.
    let low = design_filter(FilterFamily::Bessel, ResponseType::Lowpass, 1, 1000.0, 48000.0, 1.0, 40.0).unwrap_or_default();
    assert_eq!(low.len(), 1);
    for (freq, expected) in [0.0, 500.0, 1000.0, 2000.0].into_iter().zip([0.0, -0.967239, -3.010300, -7.019641]) {
        assert_close(magnitude_response_db(&low, freq, 48000.0), expected, 0.005);
    }
    let high = design_filter(FilterFamily::Bessel, ResponseType::Lowpass, 1, 5000.0, 44100.0, 1.0, 40.0).unwrap_or_default();
    for (freq, expected) in [2500.0, 5000.0, 10000.0].into_iter().zip([-0.913370, -3.010300, -8.054063]) {
        assert_close(magnitude_response_db(&high, freq, 44100.0), expected, 0.005);
    }
}
#[test]
fn bessel_unsupported_orders_return_error_not_empty_design() {
    for order in [0, 9, 10] {
        let result = design_filter(FilterFamily::Bessel, ResponseType::Lowpass, order, 1000.0, 48000.0, 1.0, 40.0);
        assert_eq!(result.err(), Some(SciFilterError::UnsupportedBesselOrder(order)));
    }
}
