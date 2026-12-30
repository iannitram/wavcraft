//! Repeat Last Command shortcut bindings and basic repeat/edit semantics.

use super::*;

#[test]
fn e5_shortcuts_bind_f3_shift_r_and_f2_ctrl_r() {
    let repeat = actions::action(ActionId::RepeatLast);
    assert_eq!(repeat.name, "edit.repeatLast");
    assert_eq!(repeat.menu, "Repeat Last Command");
    let keymap = Keymap::new();
    let repeat_keys: Vec<Shortcut> = keymap.chords(Command::Action(ActionId::RepeatLast)).collect();
    let f3 = Shortcut { cmd: false, shift: false, alt: false, key: "F3" };
    let shift_r = Shortcut { cmd: false, shift: true, alt: false, key: "R" };
    assert_eq!(repeat_keys, vec![f3, shift_r]);
    assert_eq!([repeat_keys[0].text(false), repeat_keys[1].text(false)], ["F3", "Shift+R"]);
    assert_eq!([repeat_keys[0].text(true), repeat_keys[1].text(true)], ["F3", "⇧R"]);

    let dialog = actions::action(ActionId::RepeatLastDialog);
    assert_eq!(dialog.name, "edit.repeatLastDialog");
    assert_eq!(dialog.menu, "Repeat Last Command…");
    let dialog_keys: Vec<Shortcut> = keymap.chords(Command::Action(ActionId::RepeatLastDialog)).collect();
    let f2 = Shortcut { cmd: false, shift: false, alt: false, key: "F2" };
    let ctrl_r = Shortcut { cmd: true, shift: false, alt: false, key: "R" };
    assert_eq!(dialog_keys, vec![f2, ctrl_r]);
    assert_eq!([dialog_keys[0].text(false), dialog_keys[1].text(false)], ["F2", "Ctrl+R"]);
    assert_eq!([dialog_keys[0].text(true), dialog_keys[1].text(true)], ["F2", "⌘R"]);

    let (_s, e) = editor(&[0.5, -0.5, 0.25, -0.25]);
    assert!(!e.enabled(ActionId::RepeatLast, &(0..4)));
    assert!(!e.enabled(ActionId::RepeatLastDialog, &(0..4)));
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Last Command");
    assert_eq!(e.label(ActionId::RepeatLastDialog), "Repeat Last Command…");
    assert_eq!(e.repeat_dialog(&(0..4)), RepeatDialog::Unavailable);
}

#[test]
fn e5_repeat_last_and_dialog_remember_parameterised_effect_settings() {
    let (_s, mut e) = editor(&[0.8, -0.4, 0.8, -0.4]);
    e.run_effect(1, vec![-6.0206], 0..2).unwrap();
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Gain");
    assert_eq!(e.label(ActionId::RepeatLastDialog), "Repeat Gain…");
    assert_eq!(e.repeat_dialog(&(2..4)), RepeatDialog::Effect(1, vec![-6.0206]));

    e.run(ActionId::RepeatLast, 2..4).unwrap();
    let got = read(&e);
    for (a, b) in got.iter().zip([0.4f32, -0.2, 0.4, -0.2]) {
        assert!((a - b).abs() < 1e-4, "{got:?}");
    }
    assert_eq!(e.repeat_dialog(&(0..4)), RepeatDialog::Effect(1, vec![-6.0206]));
}

#[test]
fn e5_repeat_dialog_runs_parameterless_effects_and_repeatable_edits_immediately() {
    let (_s, mut e) = editor(&[0.25, -0.75, 0.5, -0.5]);
    e.run(ActionId::Effect(0), 0..2).unwrap();
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Invert");
    assert_eq!(e.label(ActionId::RepeatLastDialog), "Repeat Invert");
    assert_eq!(e.repeat_dialog(&(2..4)), RepeatDialog::RunNow);

    e.run(ActionId::RepeatLast, 2..4).unwrap();
    assert_eq!(read(&e), vec![-0.25, 0.75, -0.5, 0.5]);

    e.run_effect(6, vec![], 0..4).unwrap();
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Remove DC Offset");
    assert_eq!(e.label(ActionId::RepeatLastDialog), "Repeat Remove DC Offset");
    assert_eq!(e.repeat_dialog(&(0..4)), RepeatDialog::RunNow);

    e.run(ActionId::Silence, 0..2).unwrap();
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Silence");
    assert_eq!(e.label(ActionId::RepeatLastDialog), "Repeat Silence");
    assert_eq!(e.repeat_dialog(&(2..4)), RepeatDialog::RunNow);
    assert_eq!(e.repeat_dialog(&(2..2)), RepeatDialog::Unavailable);
}

#[test]
fn e5_delete_is_not_repeatable_and_never_replaces_a_remembered_effect() {
    let (_s, mut e) = editor(&[0.5, 0.5, 0.5, 0.5, 0.5, 0.5]);
    e.run(ActionId::Delete, 0..2).unwrap();
    assert_eq!(read(&e), vec![0.5, 0.5, 0.5, 0.5]);
    assert!(!e.enabled(ActionId::RepeatLast, &(0..2)));
    assert!(!e.enabled(ActionId::RepeatLastDialog, &(0..2)));
    assert_eq!(e.repeat_dialog(&(0..2)), RepeatDialog::Unavailable);

    e.run_effect(1, vec![6.0206], 0..2).unwrap();
    e.run(ActionId::Delete, 0..1).unwrap();
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Gain");
    assert_eq!(e.label(ActionId::RepeatLastDialog), "Repeat Gain…");
    assert_eq!(e.repeat_dialog(&(1..3)), RepeatDialog::Effect(1, vec![6.0206]));

    e.run(ActionId::RepeatLast, 1..3).unwrap();
    let got = read(&e);
    assert_eq!(got.len(), 3);
    for a in got {
        assert!((a - 1.0).abs() < 1e-4);
    }
}
