use std::ops::Range;

use wavcraft_core::transcript::windows::{MIN_WINDOW, OVERLAP, plan};

const S: u64 = 16_000;

#[test]
fn plan_without_pauses_uses_thirty_second_windows() {
    assert_eq!(plan(&[], 90 * S), vec![0..30 * S, 29 * S..59 * S, 58 * S..88 * S, 87 * S..90 * S]);
}

#[test]
fn plan_aligns_a_window_end_to_a_pause_inside_it() {
    let pause: Range<u64> = 25 * S..26 * S;
    assert_eq!(plan(&[pause], 60 * S), vec![0..26 * S, 25 * S..55 * S, 54 * S..60 * S]);
}

#[test]
fn plan_ignores_pauses_outside_the_allowed_window() {
    let early: Range<u64> = 10 * S..11 * S;
    let late: Range<u64> = 40 * S..41 * S;
    assert_eq!(plan(&[early, late], 60 * S).first().cloned(), Some(0..30 * S));
}

#[test]
fn plan_of_zero_total_is_empty() {
    assert!(plan(&[], 0).is_empty());
}

#[test]
fn every_step_after_the_first_starts_within_one_overlap_of_the_previous_end() {
    let pause: Range<u64> = 25 * S..26 * S;
    let windows = plan(&[pause], 90 * S);
    for pair in windows.windows(2) {
        assert!(pair[1].start <= pair[0].end, "windows must move forward");
        assert!(pair[0].end - pair[1].start <= OVERLAP, "at most one second of overlap");
    }
    let full: Vec<_> = windows.iter().rev().skip(1).collect();
    for window in full {
        assert!(window.end - window.start >= MIN_WINDOW);
        assert!(window.end - window.start <= MIN_WINDOW + 6 * S);
    }
}
