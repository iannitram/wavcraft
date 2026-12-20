//! L1.19 tests covering baseline recognition and single-edit shift folding.

use super::*;

#[test]
fn l1_19_with_no_edit_the_fake_engine_hears_three_words() {
    // The baseline every expected frame below is worked out from.
    if fake_speech_child(module_path!(), "l1_19_with_no_edit_the_fake_engine_hears_three_words") {
        return;
    }
    let scratch = Scratch::new("baseline");
    let mut app = opened(&scratch);
    run(&mut app);
    // guard: already true
    assert_kept(&mut app, &[("w0", W0), ("w1", W1), ("w2", W2)]);
}

#[test]
fn l1_19_audio_deleted_before_a_word_moves_it_by_the_deleted_length() {
    // Catches: the result discarded, or pushed unfolded (w1 and w2 at their old frames), or the
    // scanned audio pushed back with it (the deleted second returns).
    if fake_speech_child(module_path!(), "l1_19_audio_deleted_before_a_word_moves_it_by_the_deleted_length") {
        return;
    }
    let scratch = Scratch::new("before");
    let mut app = opened(&scratch);
    run(&mut app);
    // One second between w0 and w1.
    delete(&mut app, 96_000, 144_000);
    assert_kept(&mut app, &[("w0", W0), ("w1", (1_392_000, 1_416_000)), ("w2", (2_784_000, 2_808_000))]);

    // "Transcribe" is a step of its own: undoing it takes the words away and keeps the delete.
    ask(&mut app, "ACTION edit.undo");
    assert_eq!(words(&app), None);
    assert_eq!(frames(&app), FRAMES - 48_000);
}

#[test]
fn l1_19_a_word_inside_the_deleted_range_is_gone() {
    // Catches: a deleted word kept (as an empty or misplaced box), or the whole result dropped.
    if fake_speech_child(module_path!(), "l1_19_a_word_inside_the_deleted_range_is_gone") {
        return;
    }
    let scratch = Scratch::new("inside");
    let mut app = opened(&scratch);
    run(&mut app);
    // 120000 frames around w1.
    delete(&mut app, 1_392_000, 1_512_000);
    assert_kept(&mut app, &[("w0", W0), ("w2", (2_712_000, 2_736_000))]);
}

#[test]
fn l1_19_a_word_partly_deleted_is_cut_to_what_is_left() {
    // Catches: a hand-rolled move that only offsets word starts, or drops every touched word,
    // instead of folding with transcript::fold_shifts.
    if fake_speech_child(module_path!(), "l1_19_a_word_partly_deleted_is_cut_to_what_is_left") {
        return;
    }
    let scratch = Scratch::new("straddle");
    let mut app = opened(&scratch);
    run(&mut app);
    // The second half of w0.
    delete(&mut app, 60_000, 84_000);
    assert_kept(&mut app, &[("w0", (48_000, 60_000)), ("w1", (1_416_000, 1_440_000)), ("w2", (2_808_000, 2_832_000))]);
}

#[test]
fn l1_19_inserted_audio_moves_the_later_words_later() {
    // Catches: only deletions folded.
    if fake_speech_child(module_path!(), "l1_19_inserted_audio_moves_the_later_words_later") {
        return;
    }
    let scratch = Scratch::new("insert");
    let mut app = opened(&scratch);
    run(&mut app);
    select(&mut app, 0, 24_000);
    ask(&mut app, "ACTION edit.copy");
    select(&mut app, 96_000, 96_000);
    ask(&mut app, "ACTION edit.paste");
    assert_eq!(frames(&app), FRAMES + 24_000);
    assert_kept(&mut app, &[("w0", W0), ("w1", (1_464_000, 1_488_000)), ("w2", (2_856_000, 2_880_000))]);
}

#[test]
fn l1_19_a_gain_change_keeps_every_frame() {
    // Catches: any edit at all discarding the result, or a same-length change treated as moving
    // (or removing) the words it covers.
    if fake_speech_child(module_path!(), "l1_19_a_gain_change_keeps_every_frame") {
        return;
    }
    let scratch = Scratch::new("gain");
    let mut app = opened(&scratch);
    run(&mut app);
    select(&mut app, 0, 1_500_000);
    let answer = ask(&mut app, "EFFECT gain gain_db=-6");
    assert!(answer.ends_with("changed=1"), "{answer}");
    assert_kept(&mut app, &[("w0", W0), ("w1", W1), ("w2", W2)]);
}
