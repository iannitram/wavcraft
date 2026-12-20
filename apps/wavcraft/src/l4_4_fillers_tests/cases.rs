//! L4.4 `FILLERS` control-verb test cases.

use super::*;

#[test]
fn l4_4_list_counts_three_fillers_and_one_pause() {
    // Catches: FILLERS not wired (ERR unknown request), a constant answer, or the default pause
    // length miscounted (0 instead of 1).
    let (_dir, mut app) = opened("list");
    assert_eq!(ask(&mut app, "FILLERS list"), "OK fillers=3 pauses=1");
}

#[test]
fn l4_4_remove_all_is_one_step_and_leaves_no_fillers() {
    // Catches: remove all doing nothing (steps unchanged, fillers still 3), one step per filler,
    // or removing more than the three fillers.
    let (_dir, mut app) = opened("remove");
    let before = steps(&mut app);
    let answer = ask(&mut app, "FILLERS remove all");
    assert_eq!(answer, "OK removed=3", "FILLERS remove all: {answer}");
    assert_eq!(steps(&mut app), before + 1, "remove all is one History step");
    assert_eq!(ask(&mut app, "FILLERS list"), "OK fillers=0 pauses=1", "the 2.0 s pause is still there");
}

#[test]
fn l4_4_shorten_500_removes_72000_frames_in_one_step() {
    // Catches: shorten not wired, a fixed removal, or a step per pause. A 2.0 s pause kept to
    // 0.5 s gives up 96,000 - 24,000 = 72,000 frames.
    let (_dir, mut app) = opened("shorten-500");
    let before_frames = frames(&mut app);
    let before_steps = steps(&mut app);
    let answer = ask(&mut app, "FILLERS shorten 500");
    assert_eq!(answer, "OK removed_frames=72000", "FILLERS shorten 500: {answer}");
    assert_eq!(before_frames - frames(&mut app), 72_000, "shorten 500 removes 72,000 frames");
    assert_eq!(steps(&mut app), before_steps + 1, "shorten is one History step");
}

#[test]
fn l4_4_shorten_250_removes_84000_frames() {
    // Catches: a hard-coded 72,000/fixed answer: another keep length must remove another number.
    // 96,000 - 12,000 = 84,000 frames go.
    let (_dir, mut app) = opened("shorten-250");
    let before_frames = frames(&mut app);
    let answer = ask(&mut app, "FILLERS shorten 250");
    assert_eq!(answer, "OK removed_frames=84000", "FILLERS shorten 250: {answer}");
    assert_eq!(before_frames - frames(&mut app), 84_000, "shorten 250 removes 84,000 frames");
}

#[test]
fn l4_4_bad_arguments_answer_err_and_change_nothing() {
    // Catches: a verb that accepts or silently ignores what it cannot do: every bad line must be
    // an ERR and leave frames, steps and the list exactly as they were.
    let (_dir, mut app) = opened("bad");
    let before_frames = frames(&mut app);
    let before_steps = steps(&mut app);
    for line in ["FILLERS banana", "FILLERS shorten -3", "FILLERS remove 99"] {
        let answer = ask(&mut app, line);
        assert!(answer.starts_with("ERR "), "{line} answers ERR: {answer}");
        assert_eq!(frames(&mut app), before_frames, "{line} changed the length");
        assert_eq!(steps(&mut app), before_steps, "{line} added a step");
    }
    assert_eq!(ask(&mut app, "FILLERS list"), "OK fillers=3 pauses=1", "the bad lines changed nothing");
}
