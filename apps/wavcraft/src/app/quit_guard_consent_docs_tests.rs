//! Several unsaved documents while consented work runs: each is asked about without stopping it.

use std::path::PathBuf;

use super::super::ux_close_tests::until;
use super::super::ux_probe_tests::{Scratch, with_tone};
use super::super::*;
use super::consent_tests::{agreed, stayed_with_the_job};
use super::tests::{click, frame};

/// The tone, unsaved and current with a job, and a second unsaved document parked.
fn two_documents(scratch: &Scratch) -> (WaveApp, u64, u64) {
    let mut app = with_tone(scratch);
    let ctx = app.ctx.clone();
    app.new_audio_file(8000, 1, 16, &ctx).expect("a second file");
    assert!(app.control_request("GENERATE tone freq=440 dur=1 amp=-12 wave=sine", &ctx).starts_with("OK"));
    until(&mut app, |a| a.rebuilding.is_none());
    let second = app.doc_id;
    app.switch_doc(0).expect("back");
    let first = app.doc_id;
    agreed(&mut app);
    (app, first, second)
}

#[test]
fn cancel_on_the_second_document_keeps_the_job() {
    let scratch = Scratch::new("consent-two");
    let (mut app, first, second) = two_documents(&scratch);
    app.doc_path = scratch.0.join("first.wav");
    click(&mut app, "button.save");
    let ctx = app.ctx.clone();
    while app.saving.is_some() {
        app.finish_saving(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close, "{:?}", app.error);
    assert_eq!((app.doc_id, app.quit.about), (first, Some(second)), "asked about where it is");
    click(&mut app, "button.cancel");
    assert_eq!(app.docs.parked().len(), 1);
    stayed_with_the_job(&mut app);
}

#[test]
fn the_parked_document_is_saved_or_discarded_where_it_is() {
    for answer in ["button.save", "button.dont_save"] {
        let scratch = Scratch::new("consent-parked");
        let (mut app, first, _) = two_documents(&scratch);
        app.saved = app.editor.as_ref().map(|e| e.history.current().clone());
        assert!(frame(&mut app, true, Vec::new()).0 && app.quit.about.is_some());
        let out: PathBuf = scratch.0.join("second.wav");
        app.scripted_pick = Some(Some(out.clone()));
        let tempo = Tempo { bpm: 93.0, ..Default::default() };
        app.docs.parked_mut()[0].tempo = tempo;
        click(&mut app, answer);
        let ctx = app.ctx.clone();
        while app.saving.is_some() {
            app.finish_saving(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!((app.doc_id, out.is_file()), (first, answer == "button.save"), "{answer}: {:?}", app.error);
        assert!(app.running.is_some(), "{answer}");
        assert_eq!(app.settings.tempo_for(&out) == tempo, answer == "button.save", "{answer}: its tempo goes with it");
        assert!(!frame(&mut app, true, Vec::new()).0, "{answer}: the window closes");
        assert!(app.running.is_none());
    }
}

#[test]
fn dont_save_stops_the_work_on_that_document_without_asking() {
    let scratch = Scratch::new("consent-discard");
    let (mut app, _, second) = two_documents(&scratch);
    let base = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    let plan = RecPlan { mode: RecMode::Insert, target: Default::default(), cursor: 0, selection: 0..0 };
    app.integrating = Some(Integrating { result: std::sync::mpsc::channel().1, base, doc_id: app.doc_id, path: PathBuf::new(), plan });
    // Agreed to with the job.
    app.quit.consent.push(super::Token::File(PathBuf::new()));
    click(&mut app, "button.dont_save");
    assert!(app.integrating.is_none(), "the take was going into the removed document");
    assert_eq!((app.doc_id, app.error.as_deref()), (second, None));
    assert!(app.running.is_none(), "it was on the removed document");
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close && !app.quit.asking);
}
