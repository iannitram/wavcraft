//! L3.5 tests for `TRANSCRIPT select` and dragging across words in the Transcript panel.

use super::*;

// L3.5 (#1663): the `TRANSCRIPT select <i> <j>` control verb sets the time selection to the
// words' `range_of`, so the ordinary edits then run on it: Delete removes the dragged words as
// one undo step and Undo brings them back. The panel's word drag (L3.5) reaches the same
// selection through the same verb; no edit code changes.

/// The `steps=<n>` field of a `STATE` answer, as a number.
fn steps_of(answer: &str) -> usize {
    answer.split_whitespace().find_map(|word| word.strip_prefix("steps=").and_then(|value| value.parse().ok())).expect("STATE carries steps=")
}

#[test]
fn transcript_select_sets_the_time_selection() {
    // The issue's Done-when: on the fixture whose words start at 48000, 60000 and 72000,
    // `TRANSCRIPT select 0 1` answers `OK selection=48000-66000` (the words' `range_of`: the
    // first word's start to the last word's end), `STATE` shows the selection, `ACTION
    // edit.delete` raises `steps` by 1 and leaves `words=1`, and `ACTION edit.undo` gives
    // `words=3`.
    //
    // Catches: `select` not wired at all (today the verb answers the usage `ERR` line), `select`
    // selecting anything other than `range_of(0, 1)`, the selection not being what the ordinary
    // edits read (Delete removing nothing or the wrong frames), and the edit not moving the
    // transcript with the audio (the words not following the delete and the undo).
    let dir = scratch("select");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);

    let before = steps_of(&ask(&mut app, "STATE"));

    assert_eq!(ask(&mut app, "TRANSCRIPT select 0 1"), "OK selection=48000-66000");

    let state = ask(&mut app, "STATE");
    assert!(state.contains(" selection=48000-66000 "), "TRANSCRIPT select did not set the time selection: {state}");

    let deleted = ask(&mut app, "ACTION edit.delete");
    assert!(deleted.starts_with("OK"), "edit.delete on the selection refused: {deleted}");
    let state = ask(&mut app, "STATE");
    assert_eq!(steps_of(&state), before + 1, "edit.delete did not raise steps by 1: {state}");
    let transcript = ask(&mut app, "TRANSCRIPT state");
    assert!(transcript.contains("words=1"), "edit.delete on words 0 and 1 did not leave one word: {transcript}");

    let undone = ask(&mut app, "ACTION edit.undo");
    assert!(undone.starts_with("OK"), "edit.undo after the delete refused: {undone}");
    let transcript = ask(&mut app, "TRANSCRIPT state");
    assert!(transcript.contains("words=3"), "edit.undo did not give the three words back: {transcript}");

    // Catches: a constant answer, and a verb that needs its indices in order. `range_of` takes
    // either order, so `select 2 1` is words 1 and 2: the second word's start to the third's end.
    assert_eq!(ask(&mut app, "TRANSCRIPT select 2 1"), "OK selection=60000-78000");
    let state = ask(&mut app, "STATE");
    assert!(state.contains(" selection=60000-78000 "), "TRANSCRIPT select 2 1 did not set the time selection: {state}");

    // Catches: Cut not running on the selection as the ordinary edit (the issue's What names
    // Delete and Cut): it removes words 1 and 2 and leaves one word, and one Undo gives them back.
    // (`steps` is not read here: the Undo above left a redo step that the Cut replaces.)
    let cut = ask(&mut app, "ACTION edit.cut");
    assert!(cut.starts_with("OK"), "edit.cut on the selection refused: {cut}");
    let state = ask(&mut app, "STATE");
    assert!(state.contains(" clip_frames=18000 "), "edit.cut did not put the selection's 18000 frames on the clipboard: {state}");
    let transcript = ask(&mut app, "TRANSCRIPT state");
    assert!(transcript.contains("words=1"), "edit.cut on words 1 and 2 did not leave one word: {transcript}");
    let undone = ask(&mut app, "ACTION edit.undo");
    assert!(undone.starts_with("OK"), "edit.undo after the cut refused: {undone}");
    let transcript = ask(&mut app, "TRANSCRIPT state");
    assert!(transcript.contains("words=3"), "edit.undo did not give the cut words back in one step: {transcript}");
}

#[test]
fn dragging_across_two_words_selects_them() {
    // The issue's What: dragging over words in the Transcript panel sets the time selection to
    // the dragged words' `range_of`, the same selection `TRANSCRIPT select 0 1` sets.
    //
    // Catches: the panel reporting the drag but the window's call site dropping it (no
    // `TRANSCRIPT select` sent), and the drag taken for a click (the cursor put at word 0's or
    // word 1's start instead of the selection spanning both).
    let dir = scratch("drag");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);
    let output = frame(&mut app, vec![]);
    let zone = right_zone(&app);
    let alfa = word_rect(&output, zone, "Alfa").center();
    let bravo = word_rect(&output, zone, "Bravo").center();

    let _ = frame(&mut app, vec![egui::Event::PointerMoved(alfa)]);
    let _ = frame(&mut app, pointer(alfa, true));
    let _ = frame(&mut app, vec![egui::Event::PointerMoved(bravo)]);
    let _ = frame(&mut app, pointer(bravo, false));

    let state = ask(&mut app, "STATE");
    assert!(state.contains(" selection=48000-66000 "), "a drag from word 0 to word 1 did not select both words: {state}");
}
