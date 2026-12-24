//! The dialogs' button rows (design audit dialogs-18): the close box and Esc do what Cancel does,
//! Esc goes to the dialog on top only, and only the button Enter presses is filled.

use egui::{Event, Key, Modifiers, Rect, vec2};

use super::dialog_tests::{SCREEN, drag, opened, windows};
use super::ux_probe_tests::{Scratch, at, frame, settle, texts, with_tone};
use super::*;

fn esc(app: &mut WaveApp) {
    let key = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    frame(app, SCREEN, vec![key]);
    settle(app);
}

/// Click the close box of a window that takes `rect`.
fn close_box(app: &mut WaveApp, rect: Rect) {
    let x = rect.right_top() + vec2(-16.0, 16.0);
    drag(app, x, x);
    settle(app);
}

/// Every prompt and dialog that asks: how to open it, and whether it is still up.
#[test]
fn the_close_box_and_esc_cancel() {
    type Case = (&'static str, fn(&mut WaveApp), fn(&WaveApp) -> bool);
    let cases: [Case; 6] = [
        ("unsaved close", |a| a.close_doc().expect("it asks"), |a| a.confirm_close),
        ("unsaved open", |a| a.request_open(vec!["other.wav".into()]), |a| a.open_prompt || !a.open_queue.is_empty()),
        ("unsaved session", |a| a.mtv.replacing = Some(crate::multitrack_ui::Replace::NewSession), |a| a.mtv.replacing.is_some()),
        ("clear history", |a| a.confirm_clear_history = true, |a| a.confirm_clear_history),
        ("save as", |a| a.export_open = true, |a| a.export_open),
        ("new audio", |a| a.new_audio = Some(Default::default()), |a| a.new_audio.is_some()),
    ];
    for (name, open, up) in cases {
        for by_box in [false, true] {
            let scratch = Scratch::new("dialog-cancel");
            let mut app = with_tone(&scratch);
            settle(&mut app);
            let before = windows(&app);
            open(&mut app);
            settle(&mut app);
            assert!(up(&app), "{name} is up");
            let (_, rect) = opened(&app, &before);
            if by_box {
                close_box(&mut app, rect)
            } else {
                esc(&mut app)
            }
            assert!(!up(&app), "{name}: {} leaves it up", if by_box { "the close box" } else { "Esc" });
            assert!(app.editor.is_some() && app.unsaved() && app.error.is_none(), "{name}: nothing else happened: {:?}", app.error);
        }
    }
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
fn marked(app: &mut WaveApp, label: &str) -> bool {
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
