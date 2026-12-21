//! The #366 unsaved-edits prompt driven through the control channel (`OPEN_PICK`, `OPEN_ANSWER`,
//! `STATE`) on a real window (`WaveApp::new` on eframe's headless creation context).

use super::control_port_helpers::{Scratch, a_edited_over_b_waiting, a_window, ask, field, frames, settle, write_wav};

#[test]
fn cancel_keeps_the_document_and_its_edits_and_drops_the_file() {
    let scratch = Scratch::new("cancel");
    let (mut app, a, b) = a_edited_over_b_waiting(&scratch);
    assert_eq!(ask(&mut app, &format!("OPEN_PICK {}", b.display())), "OK queued=1 prompt=1");
    frames(&mut app, 20);
    assert!(app.opening.is_none(), "nothing starts opening behind the prompt");
    let state = ask(&mut app, "STATE");
    assert_eq!((field(&state, "frames").as_str(), field(&state, "unsaved").as_str()), ("300", "1"), "nothing opens behind the prompt: {state}");

    assert_eq!(ask(&mut app, "OPEN_ANSWER cancel"), "OK prompt=0");
    settle(&mut app);
    let state = ask(&mut app, "STATE");
    assert_eq!((field(&state, "frames").as_str(), field(&state, "unsaved").as_str()), ("300", "1"), "Cancel keeps A and its edits: {state}");
    assert_eq!(app.doc_path, a, "still A's own file");
    assert!(app.editor.as_ref().is_some_and(|e| e.history.cursor() > 0), "A's undo history is kept");
    assert!(ask(&mut app, "OPEN_ANSWER cancel").starts_with("ERR"), "no prompt is left");
}

#[test]
fn dont_save_drops_the_edits_and_opens_the_file() {
    let scratch = Scratch::new("discard");
    let (mut app, a, b) = a_edited_over_b_waiting(&scratch);
    assert_eq!(ask(&mut app, &format!("OPEN_PICK {}", b.display())), "OK queued=1 prompt=1");
    assert_eq!(ask(&mut app, "OPEN_ANSWER discard"), "OK prompt=0");
    settle(&mut app);
    let state = ask(&mut app, "STATE");
    assert_eq!((field(&state, "frames").as_str(), field(&state, "unsaved").as_str()), ("1000", "0"), "B is open, clean: {state}");
    assert_eq!(app.doc_path, b);
    let on_disk = std::fs::metadata(&a).expect("A's file").len();
    assert_eq!(on_disk, 44 + 200, "A's file was not written");
}

#[test]
fn save_writes_the_edits_then_opens_the_file() {
    let scratch = Scratch::new("save");
    let (mut app, a, b) = a_edited_over_b_waiting(&scratch);
    assert_eq!(ask(&mut app, &format!("OPEN_PICK {}", b.display())), "OK queued=1 prompt=1");
    assert_eq!(ask(&mut app, "OPEN_ANSWER save"), "OK prompt=0");
    settle(&mut app);
    let state = ask(&mut app, "STATE");
    assert_eq!((field(&state, "frames").as_str(), field(&state, "unsaved").as_str()), ("1000", "0"), "B is open, clean: {state}");
    assert_eq!(app.doc_path, b);
    let on_disk = std::fs::metadata(&a).expect("A's file").len();
    assert_eq!(on_disk, 44 + 600, "A's file holds the 300 edited frames");
}

#[test]
fn a_clean_document_opens_without_a_prompt() {
    let scratch = Scratch::new("clean");
    let (a, b) = (scratch.0.join("a.wav"), scratch.0.join("b.wav"));
    write_wav(&a, 100);
    write_wav(&b, 1000);
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();
    app.open(a, &ctx);
    settle(&mut app);
    assert_eq!(ask(&mut app, &format!("OPEN_PICK {}", b.display())), "OK queued=1 prompt=0");
    settle(&mut app);
    assert_eq!(app.doc_path, b);
}
