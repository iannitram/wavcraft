//! L1.19 tests covering dropped results when the starting step or document is gone.

use super::*;

#[test]
fn l1_19_undoing_past_the_starting_step_pushes_nothing() {
    // Catches: shifts_since's None treated as "no shifts" (the result pushed, and the redo steps
    // lost with it), or unwrapped.
    if fake_speech_child(module_path!(), "l1_19_undoing_past_the_starting_step_pushes_nothing") {
        return;
    }
    let scratch = Scratch::new("undo-past");
    let mut app = opened(&scratch);
    delete(&mut app, 96_000, 144_000);
    run(&mut app);
    ask(&mut app, "ACTION edit.undo");
    // guard: already true
    assert_dropped(&mut app);
    assert!(history(&app).can_redo(), "the redo step was lost");
}

#[test]
fn l1_19_a_starting_step_replaced_by_another_edit_pushes_nothing() {
    // Catches: the starting step remembered as a position in the History instead of a step id
    // (the new edit sits at the same position).
    if fake_speech_child(module_path!(), "l1_19_a_starting_step_replaced_by_another_edit_pushes_nothing") {
        return;
    }
    let scratch = Scratch::new("replaced");
    let mut app = opened(&scratch);
    delete(&mut app, 96_000, 144_000);
    run(&mut app);
    ask(&mut app, "ACTION edit.undo");
    delete(&mut app, 192_000, 288_000);
    // guard: already true
    assert_dropped(&mut app);
}

#[test]
fn l1_19_a_cleared_history_without_the_starting_step_pushes_nothing() {
    // Catches: a missing starting step treated as "no shifts", pushing the old frames onto the
    // edited audio.
    if fake_speech_child(module_path!(), "l1_19_a_cleared_history_without_the_starting_step_pushes_nothing") {
        return;
    }
    let scratch = Scratch::new("cleared");
    let mut app = opened(&scratch);
    run(&mut app);
    delete(&mut app, 96_000, 144_000);
    ask(&mut app, "HISTORY_CLEAR");
    // guard: already true
    assert_dropped(&mut app);
}

#[test]
fn l1_19_closing_the_document_pushes_nothing() {
    // Catches: the result unwrapped against a window with no document.
    if fake_speech_child(module_path!(), "l1_19_closing_the_document_pushes_nothing") {
        return;
    }
    let scratch = Scratch::new("close");
    let mut app = opened(&scratch);
    run(&mut app);
    delete(&mut app, 96_000, 144_000);
    ask(&mut app, "CLOSE discard");
    // guard: already true
    take_in(&mut app);
    assert!(app.editor.is_none(), "a document came back");
}

#[test]
fn l1_19_closing_the_document_pushes_nothing_onto_the_next_one() {
    // Catches: a run that outlives its closed document and lands on the one that takes its place
    // (step ids start again in every History).
    if fake_speech_child(module_path!(), "l1_19_closing_the_document_pushes_nothing_onto_the_next_one") {
        return;
    }
    let scratch = Scratch::new("close-next");
    let mut app = opened(&scratch);
    open(&mut app, &scratch, "b.wav");
    run(&mut app);
    ask(&mut app, "CLOSE discard");
    // guard: already true
    assert_dropped(&mut app);
}

#[test]
fn l1_19_another_documents_history_never_gets_the_result() {
    // Catches: the starting step id looked up in whichever History is current (step ids start
    // again in every History, so the other document seems to hold the starting step).
    if fake_speech_child(module_path!(), "l1_19_another_documents_history_never_gets_the_result") {
        return;
    }
    let scratch = Scratch::new("switch");
    let mut app = opened(&scratch);
    open(&mut app, &scratch, "b.wav");
    run(&mut app);
    ask(&mut app, "SWITCH 0");
    // guard: already true
    assert_dropped(&mut app);
}
