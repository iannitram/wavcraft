//! Tests for pitch preset ordering, intervals, lookup, and parameter conversion.

use super::*;

#[test]
fn the_table_lists_fifteen_presets_in_menu_order() {
    assert_eq!(presets().len(), 15);
    let listed: Vec<&str> = presets().iter().map(|p| p.name).collect();
    assert_eq!(listed, ORDER);
    assert_eq!(names(), ORDER);
}

#[test]
fn the_shifts_are_the_named_intervals() {
    let want = [
        ("Octave Up", 12.0, 0.0),
        ("Octave Down", -12.0, 0.0),
        ("Two Octaves Up", 24.0, 0.0),
        ("Two Octaves Down", -24.0, 0.0),
        ("Fifth Up", 7.0, 0.0),
        ("Fifth Down", -7.0, 0.0),
        ("Fourth Up", 5.0, 0.0),
        ("Fourth Down", -5.0, 0.0),
        ("Major Third Up", 4.0, 0.0),
        ("Minor Third Down", -3.0, 0.0),
        ("Semitone Up", 1.0, 0.0),
        ("Semitone Down", -1.0, 0.0),
        ("Quarter Tone Up", 0.0, 50.0),
        ("Quarter Tone Down", 0.0, -50.0),
        ("A440 to A432", 0.0, -31.77),
    ];
    for (name, semitones, cents) in want {
        let p = lookup(name).unwrap();
        assert_eq!((p.name, p.semitones, p.cents), (name, semitones, cents));
    }
}

#[test]
fn names_are_unique_ignoring_case() {
    let mut lower: Vec<String> = names().iter().map(|n| n.to_ascii_lowercase()).collect();
    lower.sort();
    lower.dedup();
    assert_eq!(lower.len(), presets().len());
}

#[test]
fn lookup_ignores_case_and_surrounding_spaces() {
    for text in ["Octave Up", "octave up", "OCTAVE UP", "  Octave Up  ", "oCtAvE uP"] {
        let p = lookup(text).unwrap();
        assert_eq!((p.name, p.semitones), ("Octave Up", 12.0), "{text:?}");
    }
    assert_eq!(lookup("fifth down").unwrap().semitones, -7.0);
}

#[test]
fn an_unknown_name_is_reported_as_typed() {
    assert_eq!(lookup("Octave Sideways"), Err(PresetError::UnknownName("Octave Sideways".to_string())));
    assert_eq!(lookup(""), Err(PresetError::UnknownName(String::new())));
    assert_eq!(lookup("Octave  Up"), Err(PresetError::UnknownName("Octave  Up".to_string())));
    assert_eq!(lookup("  Nope "), Err(PresetError::UnknownName("  Nope ".to_string())));
    assert_eq!(params_for("nope"), Err(PresetError::UnknownName("nope".to_string())));
}

#[test]
fn a_preset_converts_to_semitones_then_cents() {
    assert_eq!(lookup("Octave Up").unwrap().to_params(), Ok(vec![12.0, 0.0]));
    assert_eq!(lookup("Quarter Tone Down").unwrap().to_params(), Ok(vec![0.0, -50.0]));
    assert_eq!(params_for("fifth down"), Ok(vec![-7.0, 0.0]));
    assert_eq!(params_for("A440 to A432"), Ok(vec![0.0, -31.77]));
}

#[test]
fn every_preset_passes_the_pitch_shifters_own_validation() {
    let effect = effects::find("pitch_shift").unwrap();
    for p in presets() {
        let params = p.to_params().unwrap();
        assert_eq!(params.len(), 2, "{}", p.name);
        assert_eq!(validate(effect, &params), Ok(()), "{}", p.name);
        assert_eq!(check_shift(p.semitones, p.cents), Ok(()), "{}", p.name);
    }
}
