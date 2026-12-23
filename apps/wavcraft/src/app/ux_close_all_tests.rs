//! Close All while work runs is refused like Close, and a refusal stays as long as its cause does.

use super::ux_close_tests::{transcribe, until};
use super::ux_probe_tests::{Scratch, settle, with_tone};

#[test]
fn close_all_in_the_window_is_refused_while_work_runs() {
    let scratch = Scratch::new("close-all-busy");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.start_test_job(400, &ctx).expect("a job");
    assert_eq!(app.close_all_docs(true), Err("Wait for Test Job to finish, or cancel it".to_string()));
    until(&mut app, |a| a.running.is_none() && a.rebuilding.is_none());
    settle(&mut app);
    assert!(app.editor.is_some() && !app.close_all, "nothing is left to close by itself");
    transcribe(&mut app);
    assert_eq!(app.close_all_docs(true), Err("Wait for Transcribe to finish, or cancel it".to_string()));
    assert!(!app.close_all);
    until(&mut app, |a| !a.transcript_run.running());
}

#[test]
fn a_wait_for_the_save_stays_while_the_edit_is_rebuilt() {
    let scratch = Scratch::new("refusal-rebuild");
    let mut app = with_tone(&scratch);
    let (_tx, rx) = std::sync::mpsc::channel();
    app.rebuilding = Some(rx);
    app.error = Some("wait for the save to finish".to_string());
    app.expire_refusal();
    assert!(app.error.is_some());
    app.rebuilding = None;
    app.expire_refusal();
    assert_eq!(app.error, None);
}
