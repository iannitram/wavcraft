//! K3.4 Episode Check navigation test cases.

use super::*;

#[test]
fn next_walks_every_row_in_order_and_wraps() {
    // Catches: a step by frame only (from row 0 it would skip row 1, whose range is the same), no
    // selection or no play, and no wrap from the last row to row 0.
    if ran_in_silent_child("cases", "next_walks_every_row_in_order_and_wraps") {
        return;
    }
    let mut app = checked(&scratch("next"));
    assert_eq!(press(&mut app, "F6"), at("0", CLIP_1));
    assert_eq!(press(&mut app, "F6"), at("1", CLIP_1));
    assert_eq!(press(&mut app, "F6"), at("2", CLIP_2));
    assert_eq!(press(&mut app, "F6"), at("3", CLIP_2));
    assert_eq!(press(&mut app, "F6"), at("0", CLIP_1));
}

#[test]
fn the_roadmap_case_next_next_prev_prev() {
    // Catches: prev not stepping back one row from the current row, and prev from row 0 not
    // wrapping to the last row (the K3.4 Verify: rows 0, 1, 0, then 3).
    if ran_in_silent_child("cases", "the_roadmap_case_next_next_prev_prev") {
        return;
    }
    let mut app = checked(&scratch("roadmap"));
    assert_eq!(press(&mut app, "F6"), at("0", CLIP_1));
    assert_eq!(press(&mut app, "F6"), at("1", CLIP_1));
    assert_eq!(press(&mut app, "Shift+F6"), at("0", CLIP_1));
    assert_eq!(press(&mut app, "Shift+F6"), at("3", CLIP_2));
}

#[test]
fn prev_from_the_start_goes_to_the_last_row() {
    // Catches: prev from the cursor at frame 0 not using list::prev_before (which wraps to row 3).
    if ran_in_silent_child("cases", "prev_from_the_start_goes_to_the_last_row") {
        return;
    }
    let mut app = checked(&scratch("prev"));
    assert_eq!(press(&mut app, "Shift+F6"), at("3", CLIP_2));
    assert_eq!(press(&mut app, "Shift+F6"), at("2", CLIP_2));
    assert_eq!(press(&mut app, "Shift+F6"), at("1", CLIP_1));
}

#[test]
fn a_moved_cursor_wins_over_the_last_row() {
    // Catches: the stored row used after the selection moved off its range (from row 0 it would go
    // to row 1); from the cursor at 200000, next is row 2 and prev is row 1.
    if ran_in_silent_child("cases", "a_moved_cursor_wins_over_the_last_row") {
        return;
    }
    let mut app = checked(&scratch("cursor"));
    assert_eq!(press(&mut app, "F6"), at("0", CLIP_1));
    assert_eq!(ask(&mut app, "SELECT 200000 200000"), "OK selection=200000-200000");
    assert_eq!(press(&mut app, "F6"), at("2", CLIP_2));
    assert_eq!(ask(&mut app, "SELECT 200000 200000"), "OK selection=200000-200000");
    assert_eq!(press(&mut app, "Shift+F6"), at("1", CLIP_1));
}

#[test]
fn check_click_sets_the_current_row() {
    // Catches: CHECK click not storing its row, so next from a clicked row 2 would go by frame to
    // row 0 (wrap) or stay in place; it must go to row 3.
    if ran_in_silent_child("cases", "check_click_sets_the_current_row") {
        return;
    }
    let mut app = checked(&scratch("click"));
    assert!(ask(&mut app, "CHECK click 2").starts_with("OK selection=432000-441600 "));
    assert!(ask(&mut app, "CHECK state").ends_with(" row=2"));
    assert_eq!(press(&mut app, "F6"), at("3", CLIP_2));
}

#[test]
fn before_a_check_there_is_no_row_and_the_keys_refuse() {
    // Catches: a panic or a silent OK with no finished check, and `row=` missing from CHECK state.
    if ran_in_silent_child("cases", "before_a_check_there_is_no_row_and_the_keys_refuse") {
        return;
    }
    let mut app = opened(&scratch("none"));
    assert_eq!(ask(&mut app, "CHECK state"), "OK running=0 progress=0 findings=0 stale=0 row=-");
    assert_eq!(ask(&mut app, "KEY F6"), "ERR no findings to go to");
    assert_eq!(ask(&mut app, "KEY Shift+F6"), "ERR no findings to go to");
    assert!(ask(&mut app, "STATE").contains(" selection=0-0 "));
}
