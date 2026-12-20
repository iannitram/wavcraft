//! Match-count reporting and next/previous cursor navigation tests for Transcript search.

use super::*;

#[test]
fn transcript_find_reports_the_match_count() {
    // The issue's Verify: on the sidecar with "the" at word starts 48000, 240000 and 480000,
    // `TRANSCRIPT find the` gives `matches=3`; and the What's control command for other text.
    //
    // Catches: the control command missing (today the verb answers the usage ERR line), a
    // constant count, and a count that is not the number of the query's matches.
    let dir = scratch("count");
    let mut app = opened(&dir);
    let answer = ask(&mut app, "TRANSCRIPT find the");
    assert!(answer.starts_with("OK"), "TRANSCRIPT find the refused: {answer}");
    assert!(has_token(&answer, "matches=3"), "TRANSCRIPT find the did not report the three matches: {answer}");

    let answer = ask(&mut app, "TRANSCRIPT find cat");
    assert!(answer.starts_with("OK") && has_token(&answer, "matches=1"), "TRANSCRIPT find cat must report one match: {answer}");
    let answer = ask(&mut app, "TRANSCRIPT find the dog");
    assert!(answer.starts_with("OK") && has_token(&answer, "matches=1"), "TRANSCRIPT find the dog must report one match: {answer}");
    let answer = ask(&mut app, "TRANSCRIPT find bird");
    assert!(answer.starts_with("OK") && has_token(&answer, "matches=0"), "TRANSCRIPT find bird must report no match: {answer}");
}

#[test]
fn next_and_previous_move_the_cursor_to_the_matches_first_word() {
    // The issue's Verify: after `TRANSCRIPT find the`, `KEY Ctrl+G` twice gives
    // `cursor_frame=240000` and `KEY Ctrl+Shift+G` gives `cursor_frame=48000`. Each press moves
    // the cursor to the next or previous match's first word, the first press going from the
    // cursor at 0 to the first match at 48000.
    //
    // Catches: the keys not wired (today they answer `ERR ... is not available now`), the
    // cursor not moving, the first press skipping the first match, and next and previous
    // swapped.
    let dir = scratch("cursor");
    let mut app = opened(&dir);
    let found = ask(&mut app, "TRANSCRIPT find the");
    assert!(has_token(&found, "matches=3"), "TRANSCRIPT find the did not report the three matches: {found}");

    let next = ask(&mut app, "KEY Ctrl+G");
    assert!(next.starts_with("OK command=transcript.find_next "), "KEY Ctrl+G refused: {next}");
    let state = ask(&mut app, "STATE");
    assert!(has_token(&state, "cursor_frame=48000"), "the first KEY Ctrl+G did not put the cursor at the first match's first word: {state}");

    let next = ask(&mut app, "KEY Ctrl+G");
    assert!(next.starts_with("OK command=transcript.find_next "), "KEY Ctrl+G refused: {next}");
    let state = ask(&mut app, "STATE");
    assert!(has_token(&state, "cursor_frame=240000"), "two KEY Ctrl+G did not put the cursor at the second match's first word: {state}");

    let prev = ask(&mut app, "KEY Ctrl+Shift+G");
    assert!(prev.starts_with("OK command=transcript.find_prev "), "KEY Ctrl+Shift+G refused: {prev}");
    let state = ask(&mut app, "STATE");
    assert!(has_token(&state, "cursor_frame=48000"), "KEY Ctrl+Shift+G did not put the cursor back at the first match's first word: {state}");
}

#[test]
fn next_goes_to_the_first_word_of_a_phrase_match() {
    // The issue's What: next moves the cursor to the match's first word. "the dog" matches
    // words 2 and 3 (240000 and 300000); the cursor goes to 240000.
    //
    // Catches: the cursor put on the match's last word.
    let dir = scratch("phrase");
    let mut app = opened(&dir);
    let found = ask(&mut app, "TRANSCRIPT find the dog");
    assert!(has_token(&found, "matches=1"), "TRANSCRIPT find the dog did not report one match: {found}");
    let next = ask(&mut app, "KEY Ctrl+G");
    assert!(next.starts_with("OK command=transcript.find_next "), "KEY Ctrl+G refused: {next}");
    let state = ask(&mut app, "STATE");
    assert!(has_token(&state, "cursor_frame=240000"), "KEY Ctrl+G did not put the cursor at the first word of \"the dog\": {state}");
}
