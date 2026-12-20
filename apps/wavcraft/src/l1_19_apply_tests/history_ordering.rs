//! L1.19 tests covering multi-edit ordering and undo/redo boundary folding.

use super::*;

#[test]
fn l1_19_two_edits_are_folded_in_order() {
    // Catches: only the last edit folded, or the shifts folded newest first (w1 would be left at
    // 948000-972000).
    if fake_speech_child(module_path!(), "l1_19_two_edits_are_folded_in_order") {
        return;
    }
    let scratch = Scratch::new("order");
    let mut app = opened(&scratch);
    run(&mut app);
    // The first 10 s, w0 with them: w1 is now at 960000-984000, w2 at 2352000-2376000.
    delete(&mut app, 0, 480_000);
    // The first half of w1 where it is now.
    delete(&mut app, 960_000, 972_000);
    assert_kept(&mut app, &[("w1", (960_000, 972_000)), ("w2", (2_340_000, 2_364_000))]);
}

#[test]
fn l1_19_only_edits_made_after_the_run_started_are_folded() {
    // Catches: folding from the first History step instead of the run's starting step (the delete
    // made before the run would be applied twice).
    if fake_speech_child(module_path!(), "l1_19_only_edits_made_after_the_run_started_are_folded") {
        return;
    }
    let scratch = Scratch::new("midway");
    let mut app = opened(&scratch);
    delete(&mut app, 96_000, 144_000);
    // 64 s now: the same three windows, so the same three words in this document's frames.
    run(&mut app);
    delete(&mut app, 96_000, 144_000);
    assert_kept(&mut app, &[("w0", W0), ("w1", (1_392_000, 1_416_000)), ("w2", (2_784_000, 2_808_000))]);
}

#[test]
fn l1_19_an_undone_edit_is_not_folded() {
    // Catches: every step after the starting one folded, the redo tail included.
    if fake_speech_child(module_path!(), "l1_19_an_undone_edit_is_not_folded") {
        return;
    }
    let scratch = Scratch::new("redo-tail");
    let mut app = opened(&scratch);
    run(&mut app);
    delete(&mut app, 96_000, 144_000);
    delete(&mut app, 192_000, 288_000);
    ask(&mut app, "ACTION edit.undo");
    assert_kept(&mut app, &[("w0", W0), ("w1", (1_392_000, 1_416_000)), ("w2", (2_784_000, 2_808_000))]);
}

#[test]
fn l1_19_undone_back_to_the_starting_step_the_result_is_kept_as_heard() {
    // Catches: an empty shift list treated like an unreachable step.
    if fake_speech_child(module_path!(), "l1_19_undone_back_to_the_starting_step_the_result_is_kept_as_heard") {
        return;
    }
    let scratch = Scratch::new("undo-to-start");
    let mut app = opened(&scratch);
    run(&mut app);
    delete(&mut app, 96_000, 144_000);
    ask(&mut app, "ACTION edit.undo");
    // guard: already true
    assert_kept(&mut app, &[("w0", W0), ("w1", W1), ("w2", W2)]);
}
