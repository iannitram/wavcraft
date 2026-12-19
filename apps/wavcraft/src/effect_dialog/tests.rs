use wavcraft_core::{effects, generate};

use super::EffectDialog;

fn gain_index() -> u16 {
    effects::all().iter().position(|e| e.id() == "gain").unwrap() as u16
}

#[test]
fn opens_with_defaults_or_with_suitable_values() {
    let d = EffectDialog::new(gain_index(), None).unwrap();
    assert_eq!(d.values, vec![0.0]);
    let d = EffectDialog::new(gain_index(), Some(vec![-6.0])).unwrap();
    assert_eq!(d.values, vec![-6.0]);
    let d = EffectDialog::new(gain_index(), Some(vec![999.0])).unwrap();
    assert_eq!(d.values, vec![0.0], "values outside the range fall back to the defaults");
    assert!(EffectDialog::new(999, None).is_none());
}

#[test]
fn a_generator_dialog_opens_on_its_defaults_and_says_so() {
    let d = EffectDialog::new_generator(0, None).unwrap();
    assert!(d.generator);
    assert_eq!(d.id(), "tone");
    assert_eq!(d.values, generate::defaults(generate::all()[0]));
    let mut d = EffectDialog::new_generator(1, Some(vec![1.0, -20.0, 2.0])).unwrap();
    assert_eq!(d.id(), "noise");
    assert_eq!(d.values, vec![1.0, -20.0, 2.0]);
    d.reset();
    assert_eq!(d.values, generate::defaults(generate::all()[1]));
    assert!(EffectDialog::new_generator(99, None).is_none());
}

#[test]
fn settings_saved_before_a_new_setting_open_with_its_default() {
    let i = effects::all().iter().position(|e| e.id() == "deesser").unwrap() as u16;
    let d = EffectDialog::new(i, Some(vec![6000.0, -30.0, 10.0, 0.0])).unwrap();
    assert_eq!(d.values, vec![6000.0, -30.0, 10.0, 0.0, 3000.0, 0.0]);
}

#[test]
fn power_changes_are_reported_once() {
    let mut d = EffectDialog::new(gain_index(), None).unwrap();
    assert_eq!(d.take_changed_power(), None);
    d.frame.power = false;
    assert_eq!(d.take_changed_power(), Some(false));
    assert_eq!(d.take_changed_power(), None);
    assert!(!d.power());
}

#[test]
fn reset_restores_the_defaults() {
    let mut d = EffectDialog::new(gain_index(), Some(vec![-6.0])).unwrap();
    d.reset();
    assert_eq!(d.values, vec![0.0]);
}

#[test]
fn e6_every_effect_dialog_offers_preview() {
    for i in 0..effects::all().len() {
        let d = EffectDialog::new(i as u16, None).unwrap();
        // Audition's Normalize is a process effect: Apply and Close, no preview.
        assert_eq!(d.offers_preview(), d.id() != "normalize", "effect {} (index {i})", d.id());
    }
    assert!(!EffectDialog::new_generator(0, None).unwrap().offers_preview());
}

#[test]
fn e6_a_changed_setting_sends_exactly_one_message() {
    let mut d = EffectDialog::new(gain_index(), None).unwrap();
    assert_eq!(d.take_changed_values(), None, "an unchanged dialog sends nothing");
    d.values = vec![-6.0];
    assert_eq!(d.take_changed_values(), Some(vec![-6.0]));
    assert_eq!(d.take_changed_values(), None, "the same values are not sent twice");
    d.reset();
    assert_eq!(d.take_changed_values(), Some(vec![0.0]));
    assert_eq!(d.take_changed_values(), None);
}
