//! Tests for applying effects with parameters, rejecting out-of-range settings, and Repeat Last Command.

use super::*;

#[test]
fn gain_scales_by_db() {
    let tmp = TempDir::new("gain");
    let mut e = editor(&tmp.0, &[vec![0.5; 1000]]);
    let g = effects::find("gain").unwrap();
    let p = effects::parse_params(g, "gain_db=-6.0206").unwrap();
    let out = e.run_effect(gain_index(), p, 0..1000).unwrap();
    assert!(out.doc_changed);
    assert_eq!(e.history.undo_label(), Some("Gain"));
    assert!(mono(&e).iter().all(|v| (v - 0.25).abs() < 1e-4), "-6 dB halves the level");
}

#[test]
fn out_of_range_settings_are_refused_and_change_nothing() {
    let tmp = TempDir::new("refuse");
    let mut e = editor(&tmp.0, &[vec![0.5; 100]]);
    let before = e.history.undo_label().map(str::to_string);
    assert!(e.run_effect(gain_index(), vec![500.0], 0..100).is_err());
    assert!(e.run_effect(gain_index(), vec![], 0..100).is_err());
    assert_eq!(e.history.undo_label().map(str::to_string), before);
    assert!(mono(&e).iter().all(|v| *v == 0.5));
}

#[test]
fn the_action_row_runs_with_the_defaults() {
    let tmp = TempDir::new("row");
    let mut e = editor(&tmp.0, &[vec![0.5; 100]]);
    let g = effects::find("gain").unwrap();
    // Whatever Gain's default is, `ACTION effect.gain` applies exactly that.
    let db = effects::Params::defaults(g)[0];
    e.run(by_name("effect.gain").unwrap().id, 0..100).unwrap();
    let want = 0.5 * 10f32.powf(db as f32 / 20.0);
    assert!(mono(&e).iter().all(|v| (v - want).abs() < 1e-5));
}

#[test]
fn repeat_last_command_repeats_the_effect_with_the_same_settings() {
    let tmp = TempDir::new("repeat");
    let mut e = editor(&tmp.0, &[vec![0.5; 1000]]);
    e.run_effect(gain_index(), vec![-6.0206], 0..500).unwrap();
    assert_eq!(e.last, Some(Repeat::Effect(gain_index(), vec![-6.0206])));
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Gain");
    // Repeat on another range: same settings.
    let out = e.run(ActionId::RepeatLast, 500..1000).unwrap();
    assert!(out.doc_changed);
    assert!(mono(&e).iter().all(|v| (v - 0.25).abs() < 1e-4), "both halves at -6 dB");
    // A second repeat over the first half: -12 dB there.
    e.run(ActionId::RepeatLast, 0..500).unwrap();
    let m = mono(&e);
    assert!((m[100] - 0.125).abs() < 1e-4 && (m[700] - 0.25).abs() < 1e-4);
}

#[test]
fn a_later_command_replaces_the_remembered_effect() {
    let tmp = TempDir::new("replace");
    let mut e = editor(&tmp.0, &[vec![0.5; 1000]]);
    e.run_effect(gain_index(), vec![-6.0], 0..500).unwrap();
    e.run(ActionId::Silence, 0..100).unwrap();
    assert_eq!(e.last, Some(Repeat::Action(ActionId::Silence)));
    // A no-parameter effect is remembered too.
    e.run(by_name("effect.invert").unwrap().id, 0..100).unwrap();
    assert!(matches!(e.last, Some(Repeat::Effect(_, ref p)) if p.is_empty()));
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Invert");
}
