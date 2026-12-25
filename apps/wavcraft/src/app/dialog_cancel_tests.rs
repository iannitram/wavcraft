//! The close box and Esc do what Cancel does, in every dialog that has one (design audit
//! dialogs-18).

use egui::{Rect, vec2};

use super::dialog_keys_tests::esc;
use super::dialog_tests::{drag, opened, windows};
use super::ux_probe_tests::{Scratch, at, settle, texts, with_tone};
use super::*;

/// Click the close box of a window that takes `rect`.
pub(super) fn close_box(app: &mut WaveApp, rect: Rect) {
    let x = rect.right_top() + vec2(-16.0, 16.0);
    drag(app, x, x);
    settle(app);
}

/// A take a crashed recording left, which the Recover Unsaved Work window offers.
pub(super) fn leftover_take(app: &mut WaveApp) {
    let fmt = app.rec.start_format(Some(2));
    let take = wavcraft_core::take_recovery::UnfinishedTake { path: "a.wav".into(), marker: "a.rec".into(), fmt, frames: 48_000, header_ok: true };
    app.recovery.takes.push(take);
}

/// "Later" puts the window away; the take stays.
fn recovery_up(app: &WaveApp) -> bool {
    let id = egui::Id::new(Some(tr("dialog.recovery")));
    app.ctx.memory(|m| m.areas().visible_last_frame(&egui::LayerId::new(egui::Order::Middle, id)))
}

/// Every prompt and dialog that asks: how to open it, and whether it is still up.
#[test]
fn the_close_box_and_esc_cancel() {
    type Case = (&'static str, fn(&mut WaveApp), fn(&WaveApp) -> bool);
    fn run(app: &mut WaveApp, line: &str) {
        let ctx = app.ctx.clone();
        assert!(app.control_request(line, &ctx).starts_with("OK"), "{line}");
    }
    let cases: [Case; 21] = [
        ("unsaved close", |a| a.close_doc().expect("it asks"), |a| a.confirm_close),
        ("unsaved open", |a| a.request_open(vec!["other.wav".into()]), |a| a.open_prompt || !a.open_queue.is_empty()),
        ("unsaved session", |a| a.mtv.replacing = Some(crate::multitrack_ui::Replace::NewSession), |a| a.mtv.replacing.is_some()),
        ("clear history", |a| a.confirm_clear_history = true, |a| a.confirm_clear_history),
        ("save as", |a| a.export_open = true, |a| a.export_open),
        ("new audio", |a| a.new_audio = Some(Default::default()), |a| a.new_audio.is_some()),
        ("new recording", |a| a.rec.dialog = Some(a.rec.start_format(Some(2))), |a| a.rec.dialog.is_some()),
        ("convert", |a| run(a, "ACTION edit.convertSampleType"), |a| a.convert_dialog.is_some()),
        ("interpret", |a| run(a, "ACTION edit.interpretSampleRate"), |a| a.interpret.is_some()),
        ("insert silence", |a| run(a, "ACTION edit.insertSilence"), |a| a.insert_silence.is_some()),
        ("tempo", |a| run(a, "ACTION view.editTempo"), |a| a.tempo_dialog.is_some()),
        ("frame rate", |a| run(a, "ACTION view.time_display.custom"), |a| a.custom_fps_dialog.is_some()),
        ("raw import", |a| a.raw_import = Some(RawDialog::new("some.raw".into())), |a| a.raw_import.is_some()),
        ("restore defaults", |a| a.confirm_reset_prefs = true, |a| a.confirm_reset_prefs),
        ("speech model", |a| a.transcript_confirm = Some(true), |a| a.transcript_confirm == Some(true)),
        ("metadata", |a| a.metadata_dialog = true, |a| a.metadata_dialog),
        ("preferences", |a| a.open_preferences(), |a| a.prefs.is_some()),
        ("generator", |a| run(a, "GENERATE_DIALOG tone"), |a| a.effect_dialog.is_some()),
        ("effect", |a| run(a, "EFFECT_DIALOG parametric_eq"), |a| a.effect_dialog.is_some()),
        ("mix paste", |a| a.mix_paste = Some(mixpaste::Dialog::new()), |a| a.mix_paste.is_some()),
        ("recovery", leftover_take, recovery_up),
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
fn save_as_has_a_cancel_button() {
    let scratch = Scratch::new("dialog-save-as");
    let mut app = with_tone(&scratch);
    app.export_open = true;
    let cancel = at(&texts(&settle(&mut app)), "Cancel").center();
    drag(&mut app, cancel, cancel);
    settle(&mut app);
    assert!(!app.export_open && app.saving.is_none());
}
