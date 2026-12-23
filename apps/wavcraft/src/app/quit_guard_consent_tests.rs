//! "Quit and Stop It" is consent: the work runs on until every later prompt is passed, and a
//! close that is called off keeps it and forgets the consent.

use std::sync::atomic::AtomicU32;
use std::sync::mpsc::channel;

use super::super::ux_close_tests::{transcribe, until};
use super::super::ux_probe_tests::{Scratch, with_tone};
use super::super::*;
use super::tests::{click, frame, saved};

/// A close with a long job running, agreed to: the current document's prompt is then up.
pub(super) fn agreed(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    app.start_test_job(60_000, &ctx).expect("a job");
    assert!(frame(app, true, Vec::new()).0 && app.quit.asking);
    click(app, "button.quit_drop");
    assert!(app.running.is_some(), "nothing is stopped yet");
    assert!(frame(app, true, Vec::new()).0 && app.confirm_close && !app.quit.asking);
}

/// The job runs on, and the next close asks about it again.
pub(super) fn stayed_with_the_job(app: &mut WaveApp) {
    frame(app, false, Vec::new());
    assert!(app.running.as_ref().is_some_and(|r| !r.job.is_cancelled()) && !app.allow_close);
    assert!(frame(app, true, Vec::new()).0 && app.quit.asking, "asked again");
}

#[test]
fn cancel_or_a_save_that_fails_keeps_the_work() {
    for answer in ["button.cancel", "button.save", "dialog"] {
        let scratch = Scratch::new("consent-cancel");
        let mut app = with_tone(&scratch);
        agreed(&mut app);
        match answer {
            "button.save" => app.doc_path = scratch.0.join("no-such-folder").join("out.wav"),
            "dialog" => app.scripted_pick = Some(None),
            _ => {}
        }
        click(&mut app, if answer == "button.cancel" { answer } else { "button.save" });
        let ctx = app.ctx.clone();
        while app.saving.is_some() {
            app.finish_saving(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(!app.confirm_close && app.editor.is_some(), "{answer}");
        stayed_with_the_job(&mut app);
    }
}

#[test]
fn save_runs_beside_the_job_and_the_window_then_closes() {
    let scratch = Scratch::new("consent-save");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.doc_path = scratch.0.join("out.wav");
    agreed(&mut app);
    click(&mut app, "button.save");
    assert!(app.saving.is_some(), "not refused: {:?}", app.error);
    while app.saving.is_some() {
        app.finish_saving(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(scratch.0.join("out.wav").is_file() && app.running.is_some());
    assert!(!frame(&mut app, true, Vec::new()).0, "no second question");
    assert!(app.running.is_none(), "stopped as the window goes");
}

#[test]
fn work_that_ends_under_the_prompt_has_its_document_asked_about() {
    let scratch = Scratch::new("consent-ends");
    let mut app = saved(&scratch);
    app.mtv.ensure_session();
    app.mtv.mt.as_mut().expect("a session").add_track(Some("Extra"), 2).expect("a track");
    transcribe(&mut app);
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    click(&mut app, "button.quit_drop");
    assert!(frame(&mut app, true, Vec::new()).0 && app.mtv.replacing.is_some() && app.transcript_run.running());
    until(&mut app, |a| !a.transcript_run.running());
    click(&mut app, "button.dont_save");
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close, "the transcript is unsaved");
}

/// A new document whose worker has already answered.
fn ready_document(app: &mut WaveApp) {
    let state = app.editor.as_ref().map(|e| e.history.current().as_ref().clone()).expect("a document");
    let (tx, rx) = channel();
    app.making = Some(Making { what: "Copy to New", result: rx, progress: Arc::new(AtomicU32::new(0)) });
    tx.send(Ok(state)).expect("sent");
}

#[test]
fn a_new_document_waits_while_a_prompt_is_up() {
    let scratch = Scratch::new("consent-new-doc");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    transcribe(&mut app);
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    click(&mut app, "button.quit_drop");
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close);
    ready_document(&mut app);
    app.finish_making(&ctx);
    assert!(app.making.is_some(), "no new document under the prompt");
    click(&mut app, "button.cancel");
    app.finish_making(&ctx);
    assert!(app.making.is_none() && app.docs.parked().len() == 1);
}

#[test]
fn a_job_that_ends_while_the_close_saves_does_not_keep_the_window_open() {
    let scratch = Scratch::new("consent-held");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.doc_path = scratch.0.join("out.wav");
    app.start_test_job(1, &ctx).expect("a short job");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    click(&mut app, "button.quit_drop");
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close);
    click(&mut app, "button.save");
    // Long past the job's end: its result is ready, and waits.
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.finish_job(&ctx);
    assert!(app.running.is_some() && app.saving.is_some(), "{:?}", app.error);
    while app.saving.is_some() {
        app.finish_saving(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(!frame(&mut app, true, Vec::new()).0, "the window closes");
}

#[test]
fn work_started_later_is_asked_about_by_itself() {
    let scratch = Scratch::new("consent-later");
    let mut app = with_tone(&scratch);
    agreed(&mut app);
    ready_document(&mut app);
    click(&mut app, "button.save");
    assert!(app.saving.is_none(), "the new work is asked about first");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    let drawn = texts_of(&mut app);
    assert!(drawn.contains(&tr_args("quit.running", &["Copy to New"])), "{drawn:?}");
}

fn texts_of(app: &mut WaveApp) -> Vec<String> {
    frame(app, false, Vec::new()).1.into_iter().map(|t| t.0).collect()
}

#[test]
fn a_quit_from_the_control_channel_closes_while_the_question_is_up() {
    let scratch = Scratch::new("consent-scripted");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.start_test_job(60_000, &ctx).expect("a job");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    assert!(app.control_request("QUIT", &ctx).starts_with("ERR"), "unsaved");
    frame(&mut app, false, Vec::new());
    assert!(app.quit.asking);
    assert_eq!(app.control_request("QUIT discard", &ctx), "OK");
    assert!(!frame(&mut app, true, Vec::new()).0 && !app.quit.asking && !app.confirm_close);
}
