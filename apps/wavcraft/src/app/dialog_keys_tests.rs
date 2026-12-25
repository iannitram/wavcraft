//! The dialogs' button rows (design audit dialogs-18): Esc goes to the dialog on top only, and only the button Enter presses is filled.

use egui::{Event, Key, Modifiers};

use super::dialog_cancel_tests::close_box;
use super::dialog_tests::{SCREEN, drag, opened, windows};
use super::ux_probe_tests::{Scratch, at, frame, settle, texts, with_tone};
use super::*;

pub(super) fn esc(app: &mut WaveApp) {
    let key = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    frame(app, SCREEN, vec![key]);
    settle(app);
}

#[test]
fn esc_on_a_dialog_is_not_also_the_panels() {
    let scratch = Scratch::new("dialog-claim");
    let mut app = with_tone(&scratch);
    app.set_band(Some(Band::default()));
    app.new_audio = Some(Default::default());
    settle(&mut app);
    esc(&mut app);
    assert!(app.new_audio.is_none(), "the dialog on top closed");
    assert!(app.band.is_some(), "and the selection behind it did not see the key");
}

#[test]
fn the_close_box_of_the_quit_question_keeps_working() {
    let scratch = Scratch::new("dialog-quit");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    assert!(app.control_request("JOB testslow 30000", &ctx).starts_with("OK"));
    app.quit.asking = true;
    settle(&mut app);
    let rect = ctx.memory(|m| m.area_rect(egui::Id::new("quit-while-working"))).expect("the question");
    close_box(&mut app, rect);
    assert!(!app.quit.asking && app.running.is_some(), "as Keep Working does");
}

#[test]
fn esc_closes_the_dialog_on_top_and_leaves_the_one_below() {
    let scratch = Scratch::new("dialog-top");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    assert!(app.control_request("EFFECT_DIALOG amplify", &ctx).starts_with("OK"));
    settle(&mut app);
    app.confirm_clear_history = true;
    settle(&mut app);
    esc(&mut app);
    assert!(!app.confirm_clear_history && app.effect_dialog.is_some());
    esc(&mut app);
    assert!(app.effect_dialog.is_none());
}

/// Whether the text `label` is in the ink of a filled button.
pub(super) fn marked(app: &mut WaveApp, label: &str) -> bool {
    let ink = app.ctx.global_style().visuals.selection.stroke.color;
    let drawn = texts(&frame(app, SCREEN, Vec::new()));
    drawn.iter().rev().find(|(t, ..)| t == label).unwrap_or_else(|| panic!("no {label}: {drawn:?}")).2 == ink
}

#[test]
fn only_the_button_enter_presses_is_marked() {
    let scratch = Scratch::new("dialog-enter");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    assert!(app.control_request("EFFECT_DIALOG amplify", &ctx).starts_with("OK"));
    settle(&mut app);
    assert!(marked(&mut app, "Apply") && !marked(&mut app, "Close"));
    app.effect_dialog = None;
    assert!(app.control_request("ACTION edit.insertSilence", &ctx).starts_with("OK"));
    settle(&mut app);
    assert!(marked(&mut app, "OK") && !marked(&mut app, "Cancel"));
    app.insert_silence = None;
    app.new_audio = Some(Default::default());
    settle(&mut app);
    assert!(!marked(&mut app, "OK"), "Enter does nothing here");
    app.new_audio = None;
    app.confirm_clear_history = true;
    settle(&mut app);
    assert!(!marked(&mut app, "Clear"));
}

#[test]
fn edit_tempo_marks_ok_only_in_the_time_signature() {
    let scratch = Scratch::new("dialog-tempo");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    assert!(app.control_request("ACTION view.editTempo", &ctx).starts_with("OK"));
    let drawn = texts(&settle(&mut app));
    assert!(!marked(&mut app, "OK"), "Enter does nothing yet");
    let field = at(&drawn, "4/4").center();
    drag(&mut app, field, field);
    settle(&mut app);
    assert!(marked(&mut app, "OK"));
}

/// How to open a prompt, and the buttons it has.
type Prompt = (fn(&mut WaveApp), [&'static str; 2]);

#[test]
fn the_quit_question_and_the_unsaved_prompts_mark_no_button() {
    let prompts: [Prompt; 4] = [
        (
            |a| {
                let ctx = a.ctx.clone();
                assert!(a.control_request("JOB testslow 30000", &ctx).starts_with("OK"));
                a.quit.asking = true;
            },
            ["Quit and Stop It", "Keep Working"],
        ),
        (|a| a.close_doc().expect("it asks"), ["Save", "Cancel"]),
        (|a| a.request_open(vec!["other.wav".into()]), ["Save", "Cancel"]),
        (|a| a.mtv.replacing = Some(crate::multitrack_ui::Replace::NewSession), ["Save", "Cancel"]),
    ];
    for (open, buttons) in prompts {
        let scratch = Scratch::new("dialog-unmarked");
        let mut app = with_tone(&scratch);
        open(&mut app);
        settle(&mut app);
        for label in buttons {
            assert!(!marked(&mut app, label), "{label}");
        }
    }
}

#[test]
fn the_row_is_at_the_right_with_the_confirming_button_first() {
    let scratch = Scratch::new("dialog-row");
    let mut app = with_tone(&scratch);
    for (open, confirm) in [("ACTION edit.convertSampleType", "OK"), ("ACTION edit.insertSilence", "OK"), ("GENERATE_DIALOG tone", "OK")] {
        let ctx = app.ctx.clone();
        settle(&mut app);
        let before = windows(&app);
        assert!(app.control_request(open, &ctx).starts_with("OK"));
        let drawn = texts(&settle(&mut app));
        let (_, rect) = opened(&app, &before);
        let cancel = at(&drawn, "Cancel");
        let ok = at(&drawn, confirm);
        assert!(ok.right() < cancel.left() && (ok.center().y - cancel.center().y).abs() < 1.0, "{open}");
        assert!(rect.right() - cancel.right() < 36.0, "{open}: {cancel:?} in {rect:?}");
        assert!(ok.left() > rect.left() + rect.width() * 0.3, "{open}: {ok:?} in {rect:?}");
        esc(&mut app);
    }
}
