//! K4.8 tests covering redo/jump staleness, true-peak limiter, and unrepairable clipping.

use super::*;

/// Fix the DC row, then move history by `how`: the list must be stale and refuse a fix.
fn stale_after(name: &str, how: impl Fn(&mut WaveApp)) {
    let mut app = checked(&scratch(name));
    let dc = row_of(&mut app, "DC offset");
    fix_row(&mut app, dc);
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
    how(&mut app);
    idle(&mut app);
    let steps_before = steps(&mut app);
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "1", "{name}");
    let answer = ask(&mut app, "CHECK fix 0");
    assert!(answer.starts_with("ERR ") && answer.contains("stale"), "{name}: {answer}");
    assert_eq!(steps(&mut app), steps_before);
}

#[test]
fn the_list_is_stale_after_a_redo_a_history_jump_and_another_edit() {
    // Catches: staleness tracked for undo only. Undo then redo lands on the fix's step again, but
    // the list was adopted for that step, so redo back to it is fresh; the redo test goes one past:
    // undo twice then redo once, which is a step the list was not made for.
    if ran_in_silent_child(module_path!(), "the_list_is_stale_after_a_redo_a_history_jump_and_another_edit") {
        return;
    }
    // Redo: fix DC then Dead air (two steps); undo both, redo one.
    let mut app = checked(&scratch("stale-redo"));
    let dc = row_of(&mut app, "DC offset");
    fix_row(&mut app, dc);
    let dead = row_of(&mut app, "Dead air");
    fix_row(&mut app, dead);
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "1");
    assert!(ask(&mut app, "ACTION edit.redo").starts_with("OK"));
    // Redo returns to the step the list was adopted for.
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    assert!(ask(&mut app, "ACTION edit.redo").starts_with("OK"));
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "1", "redo onto a step the list was not made for");
    idle(&mut app);
    let answer = ask(&mut app, "CHECK fix 0");
    assert!(answer.contains("stale"), "{answer}");
    // A History jump to the first step.
    stale_after("stale-jump", |app| {
        let answer = ask(app, "HISTORY 0");
        assert!(answer.starts_with("OK"), "{answer}");
    });
    // Another edit: a Delete of the selection through the app's own command.
    stale_after("stale-edit", |app| {
        assert!(ask(app, "SELECT 100 200").starts_with("OK"));
        let answer = ask(app, "ACTION edit.delete");
        assert!(answer.starts_with("OK"), "{answer}");
    });
}

#[test]
fn a_true_peak_row_has_the_limiter_fix() {
    // Catches: the panel or verb not offering K4.6's limiter for True peak, or the fix not
    // landing as one History step with its row dropped. The planted clip also yields a True peak
    // finding, so the fixture has one.
    if ran_in_silent_child(module_path!(), "a_true_peak_row_has_the_limiter_fix") {
        return;
    }
    let mut app = checked(&scratch("truepeak"));
    let tp = row_of(&mut app, "True peak");
    let labels = app.check_run.report().map(check_fix::fix_labels).expect("a report");
    assert_eq!(labels[tp], Some("Limiter"));
    let (steps_before, findings_before) = (steps(&mut app), findings(&mut app));
    fix_row(&mut app, tp);
    assert_eq!(steps(&mut app), steps_before + 1);
    assert_eq!(findings(&mut app), findings_before - 1);
}

#[test]
fn a_held_level_that_cannot_be_declipped_keeps_its_row_and_records_no_step() {
    // Catches: a row dropped as if it had been fixed when DeClipper changes nothing (a run past
    // its repair limit): the clipped stretch is made one constant 1600-frame plateau.
    if ran_in_silent_child(module_path!(), "a_held_level_that_cannot_be_declipped_keeps_its_row_and_records_no_step") {
        return;
    }
    let dir = scratch("held");
    let wav = dir.join("faults.wav");
    write_wav(&wav);
    let mut bytes = std::fs::read(&wav).expect("read the test WAV");
    for i in CLIP {
        let at = 44 + i as usize * 4;
        bytes[at..at + 2].copy_from_slice(&32767_i16.to_le_bytes());
    }
    std::fs::write(&wav, bytes).expect("rewrite the test WAV");
    let mut app = checked_file(&dir, &wav);
    let (all, steps_before) = (rows(&mut app), steps(&mut app));
    let clip = row_of(&mut app, "Clipping");
    fix_row(&mut app, clip);
    assert_eq!(steps(&mut app), steps_before);
    assert_eq!(rows(&mut app), all);
}
