//! Tests for shift limits, ratios, error messages, and end-to-end pitch shifting.

use super::*;

#[test]
fn the_limits_are_accepted() {
    assert_eq!(check_shift(24.0, 100.0), Ok(()));
    assert_eq!(check_shift(-24.0, -100.0), Ok(()));
    assert_eq!(check_shift(0.0, 0.0), Ok(()));
}

#[test]
fn out_of_range_semitones_are_refused() {
    assert_eq!(check_shift(30.0, 0.0), out_of_range("semitones", 30.0, -24.0, 24.0));
    assert_eq!(check_shift(24.5, 0.0), out_of_range("semitones", 24.5, -24.0, 24.0));
    assert_eq!(check_shift(-24.5, 0.0), out_of_range("semitones", -24.5, -24.0, 24.0));
}

#[test]
fn out_of_range_cents_are_refused() {
    assert_eq!(check_shift(0.0, 200.0), out_of_range("cents", 200.0, -100.0, 100.0));
    assert_eq!(check_shift(0.0, 100.5), out_of_range("cents", 100.5, -100.0, 100.0));
    assert_eq!(check_shift(0.0, -100.5), out_of_range("cents", -100.5, -100.0, 100.0));
}

#[test]
fn semitones_are_checked_before_cents() {
    assert_eq!(check_shift(30.0, 200.0), out_of_range("semitones", 30.0, -24.0, 24.0));
}

#[test]
fn not_finite_values_are_refused() {
    assert!(matches!(check_shift(f64::NAN, 0.0), Err(PresetError::OutOfRange { param: "semitones", .. })));
    assert!(matches!(check_shift(f64::INFINITY, 0.0), Err(PresetError::OutOfRange { param: "semitones", .. })));
    assert!(matches!(check_shift(0.0, f64::NAN), Err(PresetError::OutOfRange { param: "cents", .. })));
    assert!(matches!(check_shift(0.0, f64::NEG_INFINITY), Err(PresetError::OutOfRange { param: "cents", .. })));
}

#[test]
fn converting_a_preset_checks_its_values() {
    let high = PitchPreset { name: "high", semitones: 25.0, cents: 0.0 };
    assert_eq!(high.to_params(), Err(PresetError::OutOfRange { param: "semitones", value: 25.0, min: -24.0, max: 24.0 }));
    let sharp = PitchPreset { name: "sharp", semitones: 0.0, cents: 101.0 };
    assert_eq!(sharp.to_params(), Err(PresetError::OutOfRange { param: "cents", value: 101.0, min: -100.0, max: 100.0 }));
}

#[test]
fn the_ratio_is_two_to_the_total_semitones_over_twelve() {
    assert!(close(lookup("Octave Up").unwrap().ratio(), 2.0));
    assert!(close(lookup("Octave Down").unwrap().ratio(), 0.5));
    assert!(close(lookup("Two Octaves Up").unwrap().ratio(), 4.0));
    assert!(close(lookup("Fifth Up").unwrap().ratio(), 1.4983070768766815));
    assert!(close(lookup("Quarter Tone Up").unwrap().ratio(), 1.029302236643492));
    assert!(close(lookup("A440 to A432").unwrap().ratio(), 0.9818162840271993));
    assert!(close(PitchPreset { name: "x", semitones: 11.0, cents: 100.0 }.ratio(), 2.0));
    assert!(close(PitchPreset { name: "y", semitones: -3.0, cents: 0.0 }.ratio(), 0.8408964152537145));
}

#[test]
fn the_messages_name_what_went_wrong() {
    let unknown = PresetError::UnknownName("nope".to_string()).to_string();
    assert!(unknown.contains("nope"), "{unknown}");
    let range = check_shift(30.0, 0.0).unwrap_err().to_string();
    assert!(range.contains("semitones") && range.contains("30") && range.contains("-24 to 24"), "{range}");
    let cents = check_shift(0.0, -150.0).unwrap_err().to_string();
    assert!(cents.contains("cents") && cents.contains("-150") && cents.contains("-100 to 100"), "{cents}");
}

#[test]
fn octave_up_and_down_move_a_440_hz_tone_by_an_octave() {
    let input: Vec<f32> = (0..3 * RATE as usize).map(|i| (0.5 * (TAU * 440.0 * i as f64 / RATE as f64).sin()) as f32).collect();
    let up = run_preset("up", "octave up", &input);
    let f = peak_hz(&up, RATE as usize / 2, 5 * RATE as usize / 2, 800, 960);
    assert!((878..=882).contains(&f), "measured {f} Hz");
    let down = run_preset("down", "Octave Down", &input);
    let f = peak_hz(&down, RATE as usize / 2, 5 * RATE as usize / 2, 150, 300);
    assert!((218..=222).contains(&f), "measured {f} Hz");
}
