//! Tests for the `CHECK pin <n>` control command.

use super::map_helpers::{checked_row, list_rows, reset};
use super::*;

#[test]
fn check_pin_selects_every_row() {
    // Catches: CHECK pin not wired at all; an OK that leaves the selection alone; it selecting by
    // frame rather than by `CHECK list` row (the two rows of a clip share a range, so `row=` tells
    // them apart); and it skipping the rest of `CHECK click` (the checked row and playing).
    if ran_in_silent_child("control_pin", "check_pin_selects_every_row") {
        return;
    }
    let mut app = checked(&scratch("pin"));
    let rows = list_rows(&mut app);
    assert_eq!(rows.len(), 4, "the file gives the four rows of CHECK list");
    assert_eq!(rows, [(144_000, 144_480), (144_000, 144_480), (432_000, 432_480), (432_000, 432_480)], "the rows of ROWS");
    for (i, (start, end)) in rows.iter().enumerate() {
        reset(&mut app);
        let answer = ask(&mut app, &format!("CHECK pin {i}"));
        assert_eq!(answer, format!("OK selection={start}-{end} playing=1"), "CHECK pin {i} answers as CHECK click {i} does");
        assert_eq!(selection(&mut app), format!("{start}-{end}"), "the selection is row {i}'s range");
        assert_eq!(checked_row(&mut app), i.to_string(), "row {i} is the checked row");
        assert_eq!(field(&ask(&mut app, "STATE"), "playing"), "1", "CHECK pin {i} starts playing");
    }
}

#[test]
fn check_pin_refuses_without_a_finished_check_or_a_bad_row() {
    // guard: already true
    // Catches: a panic or a silent OK before a check has finished, and a row past the end moving
    // the selection.
    if ran_in_silent_child("control_pin", "check_pin_refuses_without_a_finished_check_or_a_bad_row") {
        return;
    }
    let mut app = opened(&scratch("pin-none"));
    assert!(ask(&mut app, "CHECK pin 0").starts_with("ERR"), "no finished check: no row to pin");
    assert!(ask(&mut app, "CHECK pin").starts_with("ERR"), "no row named is a refusal");
    let mut app = checked(&scratch("pin-bad"));
    assert_eq!(ask(&mut app, "SELECT 1000 2000"), "OK selection=1000-2000");
    assert!(ask(&mut app, "CHECK pin 999").starts_with("ERR"), "row 999 is past the last row");
    assert_eq!(selection(&mut app), "1000-2000", "a bad row leaves the selection alone");
}
