//! K4.8 tests covering DC offset, dead air, invalid rows, and stale-list refusal.

use super::*;

#[test]
fn fixing_dc_offset_is_one_step_drops_the_row_and_undo_makes_the_list_stale() {
    // Catches: no History step or two, the row not dropped, and an undo that leaves stale=0.
    if ran_in_silent_child(module_path!(), "fixing_dc_offset_is_one_step_drops_the_row_and_undo_makes_the_list_stale") {
        return;
    }
    let mut app = checked(&scratch("dc"));
    let before = rows(&mut app);
    let row = row_of(&mut app, "DC offset");
    assert_eq!((before[row].1, before[row].2), (u64::from(DC.start), u64::from(DC.end)), "{before:?}");
    let (steps_before, findings_before) = (steps(&mut app), findings(&mut app));
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
    let dc_before = left_mean(&app, DC);
    assert!(dc_before.abs() > 0.05, "the planted offset is in the audio: {dc_before}");
    assert_eq!(ask(&mut app, &format!("CHECK fix {row}")), "OK");
    // The job is in flight: nothing has landed yet.
    assert!(app.running.is_some());
    assert_eq!(steps(&mut app), steps_before);
    idle(&mut app);
    assert_eq!(steps(&mut app), steps_before + 1);
    assert_eq!(findings(&mut app), findings_before - 1);
    // Catches: a fix that records a step but leaves the offset in the samples.
    let dc_after = left_mean(&app, DC);
    assert!(dc_after.abs() < 0.01, "the offset is gone: {dc_after}");
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
    // An effect keeps the length, so the other rows stay where they were.
    let mut expected = before.clone();
    expected.remove(row);
    assert_eq!(rows(&mut app), expected);
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "1");
    // Undo brings the offset back, and a new scan finds it again.
    assert!(left_mean(&app, DC).abs() > 0.05);
    scan(&mut app);
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
    assert_eq!(rows(&mut app), before);
}

#[test]
fn fixing_dead_air_deletes_it_and_shifts_the_later_rows() {
    // Catches: a Delete fix that leaves the later rows where they were (they must move back by the
    // deleted length), or that does not drop the fixed row.
    if ran_in_silent_child(module_path!(), "fixing_dead_air_deletes_it_and_shifts_the_later_rows") {
        return;
    }
    let mut app = checked(&scratch("dead"));
    let before = rows(&mut app);
    let row = row_of(&mut app, "Dead air");
    let (start, end) = (before[row].1, before[row].2);
    let (steps_before, frames_before) = (steps(&mut app), field(&ask(&mut app, "STATE"), "frames="));
    fix_row(&mut app, row);
    assert_eq!(steps(&mut app), steps_before + 1);
    assert_eq!(findings(&mut app), before.len() - 1);
    let frames_after: u64 = field(&ask(&mut app, "STATE"), "frames=").parse().expect("frames");
    assert_eq!(frames_after, frames_before.parse::<u64>().expect("frames") - (end - start));
    let mut expected = before.clone();
    expected.remove(row);
    for r in &mut expected {
        if r.1 >= end {
            r.1 -= end - start;
            r.2 -= end - start;
        }
    }
    assert_eq!(rows(&mut app), expected);
}

#[test]
fn a_bad_row_is_refused_and_a_second_fix_takes_the_new_row() {
    // Catches: a panic or silent OK for a row past the end, and a second
    // CHECK fix of the same row number acting on the old row instead of what moved into its place.
    if ran_in_silent_child(module_path!(), "a_bad_row_is_refused_and_a_second_fix_takes_the_new_row") {
        return;
    }
    let mut app = checked(&scratch("refuse"));
    let n = rows(&mut app).len();
    let out_of_range = ask(&mut app, &format!("CHECK fix {n}"));
    assert_eq!(out_of_range, format!("ERR CHECK fix <row>, 0 to {}", n - 1));
    // Catches: a negative row parsed as something else (or acted on): it answers as an out-of-range row.
    for line in ["CHECK fix", "CHECK fix x", "CHECK fix -1"] {
        assert_eq!(ask(&mut app, line), out_of_range, "{line}");
    }
    assert_eq!(steps(&mut app), 1);
    // Fix the same row number twice: the second acts on what is now at that row (the Clipping row
    // takes the dead air's place at 0), not on the row already fixed.
    let steps_before = steps(&mut app);
    let dead = row_of(&mut app, "Dead air");
    fix_row(&mut app, dead);
    assert_eq!(rows(&mut app).iter().filter(|r| r.0 == "Dead air").count(), 0);
    assert_eq!(rows(&mut app)[dead].0, "Clipping");
    fix_row(&mut app, dead);
    assert_eq!(steps(&mut app), steps_before + 2);
}

#[test]
fn a_stale_list_is_not_fixed() {
    // Catches: a fix run on rows that no longer match the document (after an undo or any edit).
    if ran_in_silent_child(module_path!(), "a_stale_list_is_not_fixed") {
        return;
    }
    let mut app = checked(&scratch("stale"));
    let dc = row_of(&mut app, "DC offset");
    fix_row(&mut app, dc);
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    idle(&mut app);
    let steps_before = steps(&mut app);
    let answer = ask(&mut app, &format!("CHECK fix {dc}"));
    assert!(answer.starts_with("ERR ") && answer.contains("stale"), "{answer}");
    assert_eq!(steps(&mut app), steps_before);
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "1");
}
