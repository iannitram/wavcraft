//! Repeat Last Command coverage across registered effects and dialog states.

use super::*;

#[test]
fn e5_repeat_last_reuses_the_non_default_settings_of_the_original_effects() {
    // The original table's effects, looked up by id rather than registry position. Parametric EQ
    // carries 32 settings (with the first 10 keeping the legacy band slots) and Notch Filter 22,
    // and the filters' slope is a choice index (1 is 24 dB/oct), so those vectors carry the
    // original non-default values in the current order.
    let mut eq = effects::Params::defaults(&effects::ParametricEq);
    eq[..10].copy_from_slice(&[120.0, 3.0, 1200.0, -3.0, 1.5, 6000.0, 2.0, 0.8, 6000.0, 2.0]);
    let mut notch = effects::Params::defaults(&effects::Notch);
    notch[..3].copy_from_slice(&[1000.0, -48.0, 1.0]);
    let cases: [(&str, Vec<f64>, RepeatDialog); 7] = [
        ("invert", vec![], RepeatDialog::RunNow),
        ("gain", vec![-3.0], RepeatDialog::Effect(1, vec![-3.0])),
        ("parametric_eq", eq.clone(), RepeatDialog::Effect(2, eq)),
        ("high_pass", vec![250.0, 1.0], RepeatDialog::Effect(3, vec![250.0, 1.0])),
        ("low_pass", vec![2500.0, 1.0], RepeatDialog::Effect(4, vec![2500.0, 1.0])),
        ("notch", notch.clone(), RepeatDialog::Effect(5, notch)),
        ("dc_offset", vec![], RepeatDialog::RunNow),
    ];
    let half: Vec<f32> = (0..32).map(|k| 0.25 + 0.5 * (k as f32 * 0.375).sin()).collect();
    let mut input = half.clone();
    input.extend_from_slice(&half);
    for (id, params, expected_dialog) in cases {
        let i = effects::all().iter().position(|effect| effect.id() == id).expect("effect is registered");
        let (_s, mut repeated) = editor(&input);
        repeated.run_effect(i as u16, params.clone(), 0..32).unwrap();
        assert_eq!(repeated.repeat_dialog(&(32..64)), expected_dialog);
        repeated.run(ActionId::RepeatLast, 32..64).unwrap();

        // What a second direct run of the same effect would produce. Some effects read the
        // audio around the range, so the two halves alone are not compared.
        let (_s2, mut direct) = editor(&input);
        direct.run_effect(i as u16, params.clone(), 0..32).unwrap();
        direct.run_effect(i as u16, params, 32..64).unwrap();

        assert_eq!(read(&repeated), read(&direct), "effect {i} ({id})");
    }
}

#[test]
fn e5_repeat_last_matches_a_direct_run_for_every_registered_effect_with_defaults() {
    let half: Vec<f32> = (0..32).map(|k| 0.25 + 0.5 * (k as f32 * 0.375).sin()).collect();
    let mut input = half.clone();
    input.extend_from_slice(&half);
    let (print_dir, seeder) = editor(&vec![0.0; 8192]);
    let print = wavcraft_core::noise::capture(seeder.history.current(), 0..8192).unwrap();
    wavcraft_core::noise::set_current(print);
    drop(print_dir);
    for (i, effect) in effects::all().iter().enumerate() {
        let params = effects::Params::defaults(*effect);
        let expected_dialog = if params.is_empty() { RepeatDialog::RunNow } else { RepeatDialog::Effect(i as u16, params.clone()) };
        let (_s, mut repeated) = editor(&input);
        repeated.run_effect(i as u16, params.clone(), 0..32).unwrap();
        assert_eq!(repeated.repeat_dialog(&(32..64)), expected_dialog);
        repeated.run(ActionId::RepeatLast, 32..64).unwrap();

        // What a second direct run of the same effect would produce. Some effects read the
        // audio around the range, so the two halves alone are not compared.
        let (_s2, mut direct) = editor(&input);
        direct.run_effect(i as u16, params.clone(), 0..32).unwrap();
        direct.run_effect(i as u16, params, 32..64).unwrap();

        assert_eq!(read(&repeated), read(&direct), "effect {i} ({})", effect.id());
    }
}

#[test]
fn e5_repeat_dialog_reopens_insert_silence_and_disables_on_empty_doc() {
    let (_s, mut e) = editor(&[1.0, 2.0, 3.0, 4.0]);
    e.insert_silence(2, 3).unwrap();
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Insert Silence");
    assert_eq!(e.label(ActionId::RepeatLastDialog), "Repeat Insert Silence…");
    assert_eq!(e.repeat_dialog(&(0..0)), RepeatDialog::InsertSilence(3));

    e.run(ActionId::Delete, 0..7).unwrap();
    assert!(!e.enabled(ActionId::RepeatLastDialog, &(0..0)));
    assert_eq!(e.repeat_dialog(&(0..0)), RepeatDialog::Unavailable);
}

#[test]
fn e5_repeat_dialog_after_amplify_3_db_returns_effect_with_its_settings() {
    let (_s, mut e) = editor(&[0.5, 0.5, 0.5, 0.5]);
    let i = effects::all().iter().position(|effect| effect.id() == "amplify").expect("amplify is registered");
    e.run_effect(i as u16, vec![3.0, 0.0, 1.0], 0..2).unwrap();
    assert_eq!(e.repeat_dialog(&(0..4)), RepeatDialog::Effect(i as u16, vec![3.0, 0.0, 1.0]));
}

#[test]
fn e5_repeat_dialog_is_unavailable_after_delete_alone() {
    let (_s, mut e) = editor(&[0.5, 0.5, 0.5, 0.5, 0.5, 0.5]);
    e.run(ActionId::Delete, 0..2).unwrap();
    assert_eq!(e.repeat_dialog(&(0..2)), RepeatDialog::Unavailable);
}
