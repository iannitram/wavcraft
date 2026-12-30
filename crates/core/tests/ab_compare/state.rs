//! State, parameter, toggle, copy, and diff tests for [`AbCompare`].

use super::*;

#[test]
fn other_is_the_opposite_side() {
    assert_eq!(Side::A.other(), Side::B);
    assert_eq!(Side::B.other(), Side::A);
}

#[test]
fn a_new_compare_holds_the_defaults_on_both_sides_with_a_active() {
    let ab = AbCompare::new(&Gain);
    assert_eq!(ab.active(), Side::A);
    assert_eq!(ab.params(Side::A), &[0.0]);
    assert_eq!(ab.params(Side::B), &[0.0]);
    assert_eq!(ab.active_params(), &[0.0]);
    assert!(!ab.differs());
}

#[test]
fn from_params_puts_the_same_settings_on_both_sides() {
    let ab = AbCompare::from_params(&[-6.0]);
    assert_eq!(ab.active(), Side::A);
    assert_eq!(ab.params(Side::A), &[-6.0]);
    assert_eq!(ab.params(Side::B), &[-6.0]);
    assert!(!ab.differs());
}

#[test]
fn set_params_stores_one_side_only_and_keeps_the_active_side() {
    let mut ab = AbCompare::new(&Gain);
    ab.set_params(&Gain, Side::B, &[-12.5]).unwrap();
    assert_eq!(ab.params(Side::A), &[0.0]);
    assert_eq!(ab.params(Side::B), &[-12.5]);
    assert_eq!(ab.active(), Side::A);
    ab.set_params(&Gain, Side::A, &[3.0]).unwrap();
    assert_eq!(ab.params(Side::A), &[3.0]);
    assert_eq!(ab.params(Side::B), &[-12.5]);
}

#[test]
fn set_params_refuses_bad_settings_and_changes_nothing() {
    let mut ab = two_sets();
    let before = ab.clone();
    let too_loud = ab.set_params(&Gain, Side::A, &[99.0]).unwrap_err();
    assert!(too_loud.contains("gain_db"), "{too_loud}");
    let too_many = ab.set_params(&Gain, Side::B, &[1.0, 2.0]).unwrap_err();
    assert!(too_many.contains("takes 1 setting"), "{too_many}");
    assert!(ab.set_params(&Gain, Side::B, &[f64::NAN]).is_err());
    assert!(ab.set_params(&Gain, Side::A, &[]).is_err());
    assert_eq!(ab, before);
}

#[test]
fn toggle_flips_and_returns_the_new_side() {
    let mut ab = AbCompare::new(&Gain);
    assert_eq!(ab.toggle(), Side::B);
    assert_eq!(ab.active(), Side::B);
    assert_eq!(ab.toggle(), Side::A);
    assert_eq!(ab.active(), Side::A);
}

#[test]
fn toggling_keeps_both_sets() {
    let mut ab = two_sets();
    ab.toggle();
    ab.toggle();
    ab.toggle();
    assert_eq!(ab.params(Side::A), &[-20.0]);
    assert_eq!(ab.params(Side::B), &[20.0]);
}

#[test]
fn set_active_chooses_a_side_and_choosing_it_again_changes_nothing() {
    let mut ab = AbCompare::new(&Gain);
    ab.set_active(Side::B);
    assert_eq!(ab.active(), Side::B);
    ab.set_active(Side::B);
    assert_eq!(ab.active(), Side::B);
    ab.set_active(Side::A);
    assert_eq!(ab.active(), Side::A);
    ab.set_active(Side::A);
    assert_eq!(ab.active(), Side::A);
}

#[test]
fn active_params_follow_the_active_side() {
    let mut ab = two_sets();
    assert_eq!(ab.active_params(), &[-20.0]);
    ab.toggle();
    assert_eq!(ab.active_params(), &[20.0]);
    ab.set_active(Side::A);
    assert_eq!(ab.active_params(), &[-20.0]);
}

#[test]
fn copy_from_a_overwrites_b_and_leaves_a_and_the_active_side() {
    let mut ab = two_sets();
    ab.copy_to_other(Side::A);
    assert_eq!(ab.params(Side::A), &[-20.0]);
    assert_eq!(ab.params(Side::B), &[-20.0]);
    assert_eq!(ab.active(), Side::A);
    assert!(!ab.differs());
}

#[test]
fn copy_from_b_overwrites_a_and_leaves_b_and_the_active_side() {
    let mut ab = two_sets();
    ab.set_active(Side::B);
    ab.copy_to_other(Side::B);
    assert_eq!(ab.params(Side::A), &[20.0]);
    assert_eq!(ab.params(Side::B), &[20.0]);
    assert_eq!(ab.active(), Side::B);
    let mut ab = two_sets();
    ab.copy_to_other(Side::B);
    assert_eq!(ab.active(), Side::A);
    assert_eq!(ab.active_params(), &[20.0]);
}

#[test]
fn differs_tells_whether_the_two_sets_are_unequal() {
    let mut ab = AbCompare::new(&Gain);
    assert!(!ab.differs());
    ab.set_params(&Gain, Side::B, &[-3.0]).unwrap();
    assert!(ab.differs());
    ab.set_params(&Gain, Side::A, &[-3.0]).unwrap();
    assert!(!ab.differs());
}
