//! A transcript that finishes reaches the document it was made from, wherever that is, and one
//! that cannot be kept is said so in the status bar.

use std::process::Command;

use wavcraft_core::autosave::JOURNAL_FILE;

use super::super::ux_close_tests::{transcribe, until};
use super::super::ux_probe_tests::{Scratch, settle, with_tone};
use super::super::*;

/// Run the test at `path` again in a child with silent output and a fake microphone, and return
/// true when it did, so the caller returns.
pub(in crate::app) fn in_child(path: &str) -> bool {
    if std::env::var("WAVCRAFT_FAKE_INPUT").as_deref() == Ok("sine:441") {
        return false;
    }
    let child = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", path])
        .env("WAVCRAFT_NO_AUDIO", "1")
        .env("WAVCRAFT_FAKE_INPUT", "sine:441")
        .output()
        .expect("run the test with fake audio");
    let out = String::from_utf8_lossy(&child.stdout);
    assert!(child.status.success() && out.contains("1 passed"), "{path} failed:\n{out}{}", String::from_utf8_lossy(&child.stderr));
    true
}

#[test]
fn a_transcript_lands_on_its_parked_document_and_is_journalled() {
    let scratch = Scratch::new("transcript-parked");
    let mut app = with_tone(&scratch);
    let (ctx, id) = (app.ctx.clone(), app.doc_id);
    let dir = app.editor.as_ref().map(|e| e.history.current().store().dir().to_path_buf()).expect("a document");
    assert!(!dir.join(JOURNAL_FILE).exists(), "never tracked yet");
    transcribe(&mut app);
    app.new_audio_file(8000, 1, 16, &ctx).expect("a second file");
    until(&mut app, |a| !a.transcript_run.running());
    assert_ne!(app.doc_id, id, "the window stays where it was");
    assert!(app.editor.as_ref().is_some_and(|e| e.history.current().transcript().is_none()));
    until(&mut app, |_| dir.join(JOURNAL_FILE).exists());
    app.switch_doc(0).expect("back");
    let history = &app.editor.as_ref().expect("the first").history;
    assert!(history.current().transcript().is_some(), "the transcript is on its document");
    assert_eq!(history.steps().last().map(|s| s.label()), Some("Transcribe"));
    assert!(app.unsaved());
}

#[test]
fn a_transcript_with_no_document_left_is_said_so() {
    let scratch = Scratch::new("transcript-closed");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    let editor = app.editor.as_ref().expect("a document");
    app.transcript_run.start_with(editor.history.current().clone(), app.doc_id + 100, editor.history.current_id(), &ctx, true);
    until(&mut app, |a| !a.transcript_run.running());
    assert_eq!(app.error, Some(tr("transcript.dropped_closed")));
    app.error = None;
    transcribe(&mut app);
    assert!(app.control_request("CLOSE discard", &ctx).starts_with("OK"));
    assert_eq!(app.error, Some(tr("transcript.dropped_closed")));
}

#[test]
fn a_transcript_whose_starting_step_is_gone_is_said_so() {
    let scratch = Scratch::new("transcript-step");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    transcribe(&mut app);
    app.run_action(ActionId::Undo, &ctx).expect("an undo");
    until(&mut app, |a| !a.transcript_run.running());
    assert_eq!(app.error, Some(tr("transcript.dropped_step")));
}

#[test]
fn a_transcript_waits_for_an_open_append_on_its_document() {
    let scratch = Scratch::new("transcript-append");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    let path = scratch.0.join("more.wav");
    app.save(&ctx, false, Some(path.clone()), false).expect("a file to add");
    until(&mut app, |a| a.saving.is_none());
    let frames = |a: &WaveApp| a.editor.as_ref().map_or(0, |e| e.history.current().len_frames());
    let before = frames(&app);
    app.start_append(false, vec![path], &ctx).expect("an append");
    transcribe(&mut app);
    app.new_audio_file(8000, 1, 16, &ctx).expect("a second file");
    std::thread::sleep(std::time::Duration::from_millis(1_500));
    app.poll_transcript();
    assert!(app.transcript_run.running(), "held while the append needs the step it started from");
    until(&mut app, |a| a.appending.is_none() && !a.transcript_run.running() && a.rebuilding.is_none());
    settle(&mut app);
    assert_eq!(app.error, None);
    assert_eq!(frames(&app), before * 2, "the append is in");
    assert!(app.editor.as_ref().is_some_and(|e| e.history.current().transcript().is_some()), "and the transcript");
}

#[test]
fn a_transcript_waits_for_a_take_into_its_parked_document() {
    if in_child("app::transcript_land::tests::a_transcript_waits_for_a_take_into_its_parked_document") {
        return;
    }
    let scratch = Scratch::new("transcript-take");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.settings.recordings_folder = Some(scratch.0.join("takes"));
    let frames = |a: &WaveApp| a.editor.as_ref().map_or(0, |e| e.history.current().len_frames());
    let before = frames(&app);
    app.start_recording_into(app.rec.start_format(Some(2)), RecMode::Insert, Default::default(), 0).expect("a take");
    transcribe(&mut app);
    app.new_audio_file(8000, 1, 16, &ctx).expect("a second file");
    std::thread::sleep(std::time::Duration::from_millis(1_500));
    app.poll_transcript();
    assert!(app.transcript_run.running(), "held while the take needs the step it started from");
    app.switch_doc(0).expect("back");
    app.finish_recording(true, &ctx);
    until(&mut app, |a| a.integrating.is_none() && !a.transcript_run.running() && a.rebuilding.is_none());
    assert_eq!(app.error, None);
    assert!(frames(&app) > before, "the take is in");
    assert!(app.editor.as_ref().is_some_and(|e| e.history.current().transcript().is_some()), "and the transcript");
}
