//! Menu-entry script picking, single-step undo, and rollback tests for `RUN_SCRIPT`.

use super::wav_io::{read_file, source_samples};
use super::*;

#[test]
fn the_menu_entry_runs_the_picked_script() {
    let scratch = Scratch::new("menu-entry");
    let mut app = a_window(&scratch);
    open(&mut app, &scratch);
    let five = script(&scratch, "five.txt", &["SELECT 1000 2000", "ACTION edit.delete", "SELECT 0 500", "EFFECT invert", "SELECT 0 10"]);
    let bad3 = script(&scratch, "bad3.txt", &["SELECT 1000 2000", "ACTION edit.delete", "ACTION edit.nope"]);
    let ctx = app.ctx.clone();
    assert_eq!(steps(&mut app), 1);

    app.scripted_pick = Some(None);
    app.pick_run_script(&ctx);
    assert!(app.error.is_none(), "a cancelled pick sets no error");
    assert_eq!(steps(&mut app), 1);
    assert_eq!(field(&ask(&mut app, "STATE"), "frames"), "10000");
    assert!(app.scripted_pick.is_none(), "the pick was taken");

    app.scripted_pick = Some(Some(bad3.clone()));
    app.pick_run_script(&ctx);
    assert!(app.error.as_deref().is_some_and(|e| e.starts_with("line 3:")), "{:?}", app.error);
    assert_eq!(steps(&mut app), 1);
    assert_eq!(field(&ask(&mut app, "STATE"), "frames"), "10000");

    app.scripted_pick = Some(Some(five.clone()));
    app.pick_run_script(&ctx);
    assert!(app.error.is_none(), "{:?}", app.error);
    assert_eq!(steps(&mut app), 2, "the script added exactly one step");
    assert_eq!(field(&ask(&mut app, "STATE"), "frames"), "9000");
}

#[test]
fn the_menu_entry_needs_an_open_file() {
    let scratch = Scratch::new("menu-no-doc");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();
    app.scripted_pick = Some(Some(scratch.0.join("x.txt")));
    app.pick_run_script(&ctx);
    assert_eq!(app.error.as_deref(), Some("no file is open"));
}

#[test]
fn one_undo_reverts_the_script() {
    let scratch = Scratch::new("one-undo");
    let mut app = a_window(&scratch);
    open(&mut app, &scratch);
    assert_eq!(steps(&mut app), 1);
    let file = script(&scratch, "script.txt", &["SELECT 1000 2000", "ACTION edit.delete", "SELECT 0 500", "EFFECT invert"]);
    assert_eq!(ask(&mut app, &format!("RUN_SCRIPT {}", file.display())), "OK replaced=2");
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "steps"), "2", "the script grew History by exactly one step: {state}");
    assert_eq!(field(&state, "frames"), "9000");
    assert_eq!(field(&state, "unsaved"), "1");
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    let state = ask(&mut app, "STATE");
    assert_eq!(field(&state, "steps"), "2");
    assert_eq!(field(&state, "cursor"), "0");
    assert_eq!(field(&state, "frames"), "10000");
    let after = scratch.0.join("after.wav");
    assert_eq!(ask(&mut app, &format!("SAVE {}", after.display())), "OK");
    settle(&mut app);
    let saved = read_file(&scratch.0.join("reader"), &after);
    let source = source_samples();
    assert_eq!(saved.len(), 2);
    for c in 0..2 {
        assert_eq!(saved[c].len(), FRAMES);
        assert!(saved[c] == source[c], "channel {c} is the source again");
    }
}

#[test]
fn a_bad_line_3_changes_nothing() {
    let scratch = Scratch::new("bad-line");
    let mut app = a_window(&scratch);
    open(&mut app, &scratch);
    assert!(ask(&mut app, "SELECT 300 400").starts_with("OK"));
    let before = ask(&mut app, "STATE");
    let want = (field(&before, "steps"), field(&before, "selection"), field(&before, "unsaved"), field(&before, "frames"));
    assert_eq!((want.1.as_str(), want.2.as_str(), want.3.as_str()), ("300-400", "0", "10000"));
    let file = script(&scratch, "bad3.txt", &["SELECT 1000 2000", "ACTION edit.delete", "ACTION edit.nope"]);
    assert_eq!(ask(&mut app, &format!("RUN_SCRIPT {}", file.display())), "ERR line 3: no action named \"edit.nope\"");
    let after = ask(&mut app, "STATE");
    assert_eq!((field(&after, "steps"), field(&after, "selection"), field(&after, "unsaved"), field(&after, "frames")), want);
    assert_eq!(field(&after, "steps"), "1");
    assert_eq!(field(&after, "cursor"), "0");
}
