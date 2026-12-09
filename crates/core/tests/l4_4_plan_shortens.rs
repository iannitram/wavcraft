use std::ops::Range;

use wavcraft_core::transcript::filler::plan_shortens;

#[test]
fn pauses_at_or_below_the_keep_length_are_not_cut() {
    assert_eq!(plan_shortens(&[100..200], 100), Vec::<Range<u64>>::new());
}

#[test]
fn longer_pauses_keep_their_ends() {
    assert_eq!(plan_shortens(&[300..1000], 100), vec![350..950]);
}

#[test]
fn zero_keep_cuts_the_whole_pause() {
    assert_eq!(plan_shortens(&[100..200], 0), vec![100..200]);
}

#[test]
fn pauses_are_returned_in_order() {
    assert_eq!(plan_shortens(&[300..1000, 2000..3000], 200), vec![400..900, 2100..2900]);
}
