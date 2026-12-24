//! The documents change under a close's prompt or its save: the user switches to, closes or
//! opens a file.

use super::super::ux_close_tests::{transcribe, until};
use super::super::ux_probe_tests::{Scratch, with_tone};
use super::super::*;
use super::tests::{click, frame, saved};

/// A saved tone, current, and an unsaved document parked.
fn second_unsaved(scratch: &Scratch) -> WaveApp {
    let mut app = saved(scratch);
    let ctx = app.ctx.clone();
    app.new_audio_file(8000, 1, 16, &ctx).expect("a second file");
    assert!(app.control_request("GENERATE tone freq=440 dur=1 amp=-12 wave=sine", &ctx).starts_with("OK"));
    until(&mut app, |a| a.rebuilding.is_none());
    app.switch_doc(0).expect("back");
    app
}

/// A Mic Check, which does not stop a switch, agreed to: the parked document's prompt is up.
fn asked_about_the_parked_one(scratch: &Scratch) -> WaveApp {
    let mut app = second_unsaved(scratch);
    app.mic = Some(MicCheck { started: Instant::now(), secs: 60.0, reply: None });
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    click(&mut app, "button.quit_drop");
    assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close && app.quit.about.is_some());
    app
}

fn written(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    while app.saving.is_some() {
        app.finish_saving(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn switching_to_the_document_asked_about_keeps_the_prompt_working() {
    for answer in ["button.save", "button.dont_save"] {
        let scratch = Scratch::new("switched-to");
        let mut app = asked_about_the_parked_one(&scratch);
        app.switch_doc(1).expect("to the one asked about");
        let out = scratch.0.join("second.wav");
        app.scripted_pick = Some(Some(out.clone()));
        click(&mut app, answer);
        written(&mut app);
        assert!(app.quit.resent, "{answer}: the close goes on: {:?}", app.error);
        assert_eq!(out.is_file(), answer == "button.save", "{answer}");
        assert!(!frame(&mut app, true, Vec::new()).0, "{answer}: the window closes");
    }
}

#[test]
fn closing_the_document_asked_about_calls_the_close_off() {
    let scratch = Scratch::new("switched-closed");
    let mut app = asked_about_the_parked_one(&scratch);
    app.switch_doc(1).expect("to the one asked about");
    app.remove_current();
    frame(&mut app, false, Vec::new());
    assert!(!app.confirm_close && !app.quit.resent && app.quit.about.is_none());
}

#[test]
fn a_file_put_in_front_while_the_close_saves_is_not_closed_on() {
    for (way, work) in [("open", false), ("new", false), ("new", true)] {
        let scratch = Scratch::new("switched-save");
        let mut app = if work { asked_about_the_parked_one(&scratch) } else { with_tone(&scratch) };
        let ctx = app.ctx.clone();
        let (other, out) = (scratch.0.join("other.wav"), scratch.0.join("out.wav"));
        app.scripted_pick = Some(Some(out.clone()));
        if !work {
            // A second file to open, then the tone unsaved again under the name the Save writes.
            app.save(&ctx, false, Some(other.clone()), false).expect("a second file");
            written(&mut app);
            (app.saved, app.doc_path) = (None, out.clone());
            assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close);
        }
        click(&mut app, "button.save");
        assert!(app.saving.is_some(), "{way}: {:?}", app.error);
        if way == "open" {
            app.open(other, &ctx);
            while app.opening.is_some() {
                app.finish_opening();
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        } else {
            app.new_audio_file(8000, 1, 16, &ctx).expect("a new file");
        }
        written(&mut app);
        assert!(out.is_file() && !app.quit.resent, "{way} {work}: {:?}", app.error);
        frame(&mut app, false, Vec::new());
        assert!(!app.confirm_close && !app.allow_close, "{way} {work}");
    }
}

#[test]
fn dont_save_on_a_parked_document_stops_its_transcript() {
    let scratch = Scratch::new("switched-transcript");
    let mut app = second_unsaved(&scratch);
    app.switch_doc(1).expect("to the second");
    transcribe(&mut app);
    app.switch_doc(0).expect("back");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    click(&mut app, "button.quit_drop");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.about.is_some());
    click(&mut app, "button.dont_save");
    assert!(app.docs.parked().is_empty() && !app.transcript_run.running());
    assert_eq!(app.error, Some(tr("transcript.dropped_closed")));
}
