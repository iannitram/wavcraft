use super::*;

#[test]
fn hz_at_fraction_guards_non_positive_and_non_finite_inputs() {
    for log in [false, true] {
        assert_eq!(hz_at_fraction(0.0, 20_000.0, log, 0.5), 0.0);
        assert_eq!(hz_at_fraction(-10.0, 20_000.0, log, 0.5), 0.0);
        assert_eq!(hz_at_fraction(20.0, 0.0, log, 0.5), 0.0);
        assert_eq!(hz_at_fraction(f32::NAN, 20_000.0, log, 0.5), 0.0);
        assert_eq!(hz_at_fraction(20.0, f32::INFINITY, log, 0.5), 0.0);
        assert_eq!(hz_at_fraction(20.0, 20_000.0, log, f32::NAN), 20.0);
        assert_eq!(hz_at_fraction(20.0, 20_000.0, log, f32::INFINITY), 20.0);
        assert_eq!(hz_at_fraction(20.0, 20_000.0, log, f32::NEG_INFINITY), 20.0);
    }
}
