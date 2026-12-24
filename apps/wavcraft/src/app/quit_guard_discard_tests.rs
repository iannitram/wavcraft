//! Removing a document, or the window going, stops each kind of work on it, and what Don't Save
//! still refuses while work has been agreed to.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;

use super::super::transcript_land::tests::in_child;
use super::super::ux_probe_tests::{Scratch, with_tone};
use super::super::*;
use super::Token;
use super::tests::saved;

fn state(app: &WaveApp) -> Arc<DocState> {
    app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document")
}

/// A take on its way into document `doc_id`.
fn going_in(app: &mut WaveApp, doc_id: u64) {
    let plan = RecPlan { mode: RecMode::Insert, target: Default::default(), cursor: 0, selection: 0..0 };
    app.integrating = Some(Integrating { result: channel().1, base: state(app), doc_id, path: PathBuf::new(), plan });
}

/// The tone parked behind a new document; the parked one's id.
fn parked(scratch: &Scratch) -> (WaveApp, u64) {
    let mut app = with_tone(scratch);
    let ctx = app.ctx.clone();
    let doc = app.doc_id;
    app.new_audio_file(8000, 1, 16, &ctx).expect("a second file");
    (app, doc)
}

#[test]
fn removing_a_parked_document_stops_its_check() {
    let scratch = Scratch::new("discard-check");
    let (mut app, doc) = parked(&scratch);
    let ctx = app.ctx.clone();
    let tone = app.docs.parked()[0].editor.as_ref().map(|e| e.history.current().clone()).expect("the tone");
    app.check_run.doc = doc;
    app.check_run.start(tone, &ctx);
    assert!(app.check_run.running());
    app.remove_parked(doc);
    assert!(!app.check_run.running());
}

#[test]
fn removing_a_parked_document_stops_its_append() {
    let scratch = Scratch::new("discard-append");
    let (mut app, doc) = parked(&scratch);
    let cancel = Arc::new(AtomicBool::new(false));
    let to = AppendTo::Current { doc_id: doc, base: state(&app) };
    app.appending = Some(Appending { to, paths: 1, result: channel().1, progress: Default::default(), cancel: cancel.clone() });
    app.remove_parked(doc);
    assert!(app.appending.is_none() && cancel.load(Ordering::Relaxed));
}

#[test]
fn a_take_going_in_is_dropped_with_its_document_only() {
    let scratch = Scratch::new("discard-take");
    let (mut app, doc) = parked(&scratch);
    going_in(&mut app, doc);
    app.remove_parked(doc);
    assert!(app.integrating.is_none(), "parked");

    let (mut app, doc) = parked(&scratch);
    going_in(&mut app, doc);
    app.remove_current();
    assert!(app.integrating.is_some(), "it goes into the other document");
    let current = app.doc_id;
    going_in(&mut app, current);
    app.remove_current();
    assert!(app.integrating.is_none(), "current");
}

#[test]
fn the_window_going_stops_a_new_document_a_take_and_a_timed_recording() {
    let scratch = Scratch::new("discard-drop");
    let mut app = saved(&scratch);
    app.making = Some(Making { what: "Copy to New", result: channel().1, progress: Default::default() });
    let current = app.doc_id;
    going_in(&mut app, current);
    let fmt = app.rec.start_format(Some(2));
    app.rec.arm(fmt, std::time::Duration::from_secs(3600), None).expect("armed");
    app.drop_work();
    assert!(app.making.is_none(), "new document");
    assert!(app.integrating.is_none(), "take");
    assert!(!app.rec.is_armed(), "timed recording");
}

#[test]
fn dont_save_still_waits_for_a_recording_or_an_effect_dialog() {
    if in_child("app::quit_guard::discard_tests::dont_save_still_waits_for_a_recording_or_an_effect_dialog") {
        return;
    }
    let scratch = Scratch::new("discard-refused");
    let mut app = saved(&scratch);
    app.settings.recordings_folder = Some(scratch.0.join("takes"));
    app.quit.consent = vec![Token::Serial(0)];
    assert_eq!(app.quit_discard_blocked(), None);
    let amplify = wavcraft_core::effects::all().iter().position(|e| e.id() == "amplify").expect("Amplify") as u16;
    app.open_effect_dialog(amplify);
    assert_eq!(app.quit_discard_blocked(), Some(tr("quit.close_dialog")));
    app.effect_dialog = None;
    app.start_recording_into(app.rec.start_format(Some(2)), RecMode::Insert, Default::default(), 0).expect("a take");
    assert_eq!(app.quit_discard_blocked().as_deref(), app.edit_lock());
    assert!(app.edit_lock().is_some());
}
