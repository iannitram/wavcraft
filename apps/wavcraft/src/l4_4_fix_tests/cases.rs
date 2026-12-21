//! Locked regression tests for `FILLERS remove` deduplication and trailing argument refusal.

use super::*;

#[test]
fn l4_4_fix_remove_repeated_index_removes_one_filler() {
    // Catches: remove not going through delete_fillers, so a repeated index such as `0,0` cuts the
    // same range twice (overlap error), or `removed` counting the list rather than distinct words.
    let (_dir, mut app) = opened("remove-repeat");
    let before = steps(&mut app);
    let answer = ask(&mut app, "FILLERS remove 0,0");
    assert_eq!(answer, "OK removed=1", "FILLERS remove 0,0: {answer}");
    assert_eq!(steps(&mut app), before + 1, "remove 0,0 is one History step");
    assert_eq!(ask(&mut app, "FILLERS list"), "OK fillers=2 pauses=1", "one of the three fillers is gone");
}

#[test]
fn l4_4_fix_trailing_argument_is_refused_and_changes_nothing() {
    // Catches: a verb that silently ignores what it cannot do: `list extra` must be an ERR and
    // leave frames, steps and the list exactly as they were.
    let (_dir, mut app) = opened("trailing");
    let before_frames = frames(&mut app);
    let before_steps = steps(&mut app);
    let answer = ask(&mut app, "FILLERS list extra");
    assert_eq!(answer, "ERR FILLERS list|remove all|<i,j>|shorten <ms>", "FILLERS list extra: {answer}");
    assert_eq!(frames(&mut app), before_frames, "list extra changed the length");
    assert_eq!(steps(&mut app), before_steps, "list extra added a step");
    assert_eq!(ask(&mut app, "FILLERS list"), "OK fillers=3 pauses=1", "list extra changed nothing");
}
