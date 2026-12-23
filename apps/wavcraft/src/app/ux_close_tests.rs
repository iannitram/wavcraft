//! Closing never drops work started on the file: under the Don't Save question, a Transcribe, an
//! Episode Check or an Open Append; and the "wait for" message goes when the work has ended.

use std::time::{Duration, Instant};

use super::ux_probe_tests::{Scratch, at, frame, settle, texts, with_tone};
use super::*;

/// Full frames until `done`.
pub(super) fn until(app: &mut WaveApp, done: impl Fn(&WaveApp) -> bool) {
    let started = Instant::now();
    while !done(app) {
        frame(app, egui::vec2(1280.0, 800.0), Vec::new());
        assert!(started.elapsed() < Duration::from_secs(30), "stuck: {:?}", app.error);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Start a Transcribe with the fake engine on the current document.
pub(super) fn transcribe(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let editor = app.editor.as_ref().expect("a document");
    app.transcript_run.start_with(editor.history.current().clone(), app.doc_id, editor.history.current_id(), &ctx, true);
}

#[test]
fn don_t_save_keeps_a_file_a_job_started_on_under_the_question() {
    let scratch = Scratch::new("close-prompt-job");
    let mut app = with_tone(&scratch);
    app.close_doc().expect("it asks first");
    let button = at(&texts(&settle(&mut app)), &tr("button.dont_save")).center();
    let ctx = app.ctx.clone();
    app.start_test_job(1_500, &ctx).expect("a job");
    let press = |pressed| egui::Event::PointerButton { pos: button, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    for event in [egui::Event::PointerMoved(button), press(true), press(false)] {
        frame(&mut app, egui::vec2(1280.0, 800.0), vec![event]);
    }
    assert!(!app.confirm_close, "answered");
    assert!(app.editor.is_some() && app.running.is_some(), "the file and its job stay");
    assert_eq!(app.error.as_deref(), Some("Wait for Test Job to finish, or cancel it"));
    until(&mut app, |a| a.running.is_none());
}

#[test]
fn close_waits_for_a_transcribe_and_the_message_goes_when_it_ends() {
    let scratch = Scratch::new("close-transcribe");
    let mut app = with_tone(&scratch);
    transcribe(&mut app);
    let why = "Wait for Transcribe to finish, or cancel it";
    assert_eq!(app.close_doc(), Err(why.to_string()));
    assert!(app.close_all_docs(false).is_err());
    app.error = Some(why.to_string());
    app.expire_refusal();
    assert_eq!(app.error.as_deref(), Some(why), "it is still running");
    until(&mut app, |a| !a.transcript_run.running());
    settle(&mut app);
    assert_eq!(app.error, None);
    assert!(app.editor.as_ref().is_some_and(|e| e.history.current().transcript().is_some()), "the transcript arrived");
}

#[test]
fn closing_another_file_leaves_a_transcribe_running() {
    let scratch = Scratch::new("close-other");
    let mut app = with_tone(&scratch);
    transcribe(&mut app);
    let ctx = app.ctx.clone();
    app.new_audio_file(8000, 1, 16, &ctx).expect("a second file");
    app.remove_current();
    assert!(app.transcript_run.running());
}

#[test]
fn close_waits_for_an_episode_check_and_an_open_append() {
    let scratch = Scratch::new("close-check");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.run_action(ActionId::EpisodeCheck, &ctx).expect("a check");
    assert_eq!(app.close_doc(), Err("Wait for Run Episode Check to finish, or cancel it".to_string()));
    until(&mut app, |a| !a.check_run.running());

    let path = scratch.0.join("more.wav");
    app.save(&ctx, false, Some(path.clone()), true).expect("a file to add");
    until(&mut app, |a| a.saving.is_none());
    app.start_append(false, vec![path], &ctx).expect("an append");
    assert_eq!(app.close_doc(), Err("Wait for Open Append to finish, or cancel it".to_string()));
    until(&mut app, |a| a.appending.is_none() && a.rebuilding.is_none());
    assert_eq!(app.error, None);
}

#[test]
fn the_wait_message_goes_with_the_job_it_names() {
    let scratch = Scratch::new("refusal-job");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.start_test_job(400, &ctx).expect("a job");
    app.open(scratch.0.join("other.wav"), &ctx);
    app.error = app.open_blocked();
    settle(&mut app);
    assert!(app.error.is_some() && app.running.is_some(), "{:?}", app.error);
    until(&mut app, |a| a.running.is_none());
    settle(&mut app);
    assert_eq!(app.error, None);
    app.error = Some("Recording: no input".to_string());
    settle(&mut app);
    assert!(app.error.is_some(), "other errors stay");
}

#[test]
fn escape_answers_the_delete_question_and_nothing_behind_it() {
    let scratch = Scratch::new("delete-escape");
    let mut app = with_tone(&scratch);
    app.selection = Selection { anchor: 4_800, head: 9_600 };
    settle(&mut app);
    app.set_band(Some(Band::new(100.0, 2_000.0, 24_000.0)));
    app.pending_delete = Some(Doomed::Rack("Demo".to_string()));
    let escape = egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    frame(&mut app, egui::vec2(1280.0, 800.0), vec![escape.clone()]);
    assert_eq!(app.pending_delete, None);
    assert!(app.band.is_some(), "the spectral selection stays");
    let view = at(&texts(&settle(&mut app)), "View").center();
    let press = |pressed| egui::Event::PointerButton { pos: view, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    for event in [egui::Event::PointerMoved(view), press(true), press(false)] {
        frame(&mut app, egui::vec2(1280.0, 800.0), vec![event]);
    }
    settle(&mut app);
    app.pending_delete = Some(Doomed::Rack("Demo".to_string()));
    frame(&mut app, egui::vec2(1280.0, 800.0), vec![escape]);
    assert_eq!(app.pending_delete, None);
    assert!(egui::Popup::is_any_open(&app.ctx), "the menu stays open");
}

#[test]
fn a_report_for_an_earlier_edit_does_not_say_ready() {
    let scratch = Scratch::new("stale-ready");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    assert!(app.control_request("NEWDOC rate=48000 ch=2 bits=32", &ctx).starts_with("OK"));
    assert!(app.control_request("GENERATE tone freq=997 dur=4 amp=-16 wave=sine", &ctx).starts_with("OK"));
    until(&mut app, |a| a.rebuilding.is_none() && a.running.is_none());
    app.selection = Selection::default();
    app.run_action(ActionId::EpisodeCheck, &ctx).expect("a check");
    until(&mut app, |a| !a.check_run.running());
    assert!(app.control_request("PANEL activate findings", &ctx).starts_with("OK"));
    let ready = tr("check.ready");
    let says_ready = |app: &mut WaveApp| texts(&settle(app)).iter().any(|(t, ..)| *t == ready);
    assert!(says_ready(&mut app), "{:?}", app.check_run.report());
    app.selection = Selection { anchor: 48_000, head: 96_000 };
    app.run_action(ActionId::Delete, &ctx).expect("an edit");
    until(&mut app, |a| a.rebuilding.is_none());
    assert!(!says_ready(&mut app));
}
