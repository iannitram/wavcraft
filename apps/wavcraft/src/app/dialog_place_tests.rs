//! Every dialog of the window opens in the middle (design audit dialogs-17).

use egui::{Pos2, Rect};

use super::dialog_cancel_tests::leftover_take;
use super::dialog_tests::{SCREEN, centred, opened, windows};
use super::ux_probe_tests::{Scratch, settle, with_tone};
use super::*;

/// Every `Dialog` the window draws, opened in turn. The Multitrack Editor's menu dialogs are held
/// to the same place by `multitrack_ui/menu/dialog_cancel_tests.rs`.
#[test]
fn every_dialog_opens_in_the_middle_of_a_1280_by_800_window() {
    type Open = Box<dyn Fn(&mut WaveApp)>;
    let ask = |line: String| -> Open {
        Box::new(move |app: &mut WaveApp| {
            let ctx = app.ctx.clone();
            let answer = app.control_request(&line, &ctx);
            assert!(answer.starts_with("OK"), "{line}: {answer}");
        })
    };
    let mut all: Vec<(String, Open)> = Vec::new();
    for page in offered::pref_pages(&PrefPage::ALL, v1::RELEASE) {
        all.push((page.title().to_string(), Box::new(move |a: &mut WaveApp| a.open_preferences_at(page))));
    }
    for e in wavcraft_core::effects::all() {
        all.push((e.id().to_string(), ask(format!("EFFECT_DIALOG {}", e.id()))));
    }
    for g in ["tone", "noise"] {
        all.push((g.to_string(), ask(format!("GENERATE_DIALOG {g}"))));
    }
    for a in ["edit.convertSampleType", "edit.interpretSampleRate", "edit.insertSilence", "view.editTempo", "view.time_display.custom"] {
        all.push((a.to_string(), ask(format!("ACTION {a}"))));
    }
    all.push(("about".into(), ask("ABOUT".into())));
    all.push(("help".into(), ask("HELP shortcuts".into())));
    all.push(("editor".into(), Box::new(|a| a.shortcut_dialog = Some(ShortcutDialog::default()))));
    all.push(("new audio".into(), Box::new(|a| a.new_audio = Some(Default::default()))));
    all.push(("clear history".into(), Box::new(|a| a.confirm_clear_history = true)));
    all.push(("reset".into(), Box::new(|a| a.confirm_reset_prefs = true)));
    all.push(("speech model".into(), Box::new(|a| a.transcript_confirm = Some(true))));
    all.push(("metadata".into(), Box::new(|a| a.metadata_dialog = true)));
    all.push(("sample stats".into(), Box::new(|a| a.stats.show = true)));
    all.push(("loudness stats".into(), Box::new(|a| a.meters.show_stats = true)));
    all.push(("mic check".into(), Box::new(|a| a.mic_dialog = Some(MicDialog { secs: 5.0, result: None }))));
    all.push(("save as".into(), Box::new(|a| a.export_open = true)));
    all.push(("new recording".into(), Box::new(|a| a.rec.dialog = Some(a.rec.start_format(Some(2))))));
    all.push(("mix paste".into(), Box::new(|a| a.mix_paste = Some(mixpaste::Dialog::new()))));
    all.push(("raw import".into(), Box::new(|a| a.raw_import = Some(RawDialog::new("some.raw".into())))));
    all.push(("recovery".into(), Box::new(leftover_take)));
    all.push(("unsaved close".into(), Box::new(|a| a.close_doc().expect("it asks"))));
    all.push(("unsaved open".into(), Box::new(|a| a.request_open(vec!["other.wav".into()]))));
    all.push(("unsaved session".into(), Box::new(|a| a.mtv.replacing = Some(crate::multitrack_ui::Replace::NewSession))));
    all.push(("new session".into(), Box::new(|a| a.mtv.open_dialog())));
    all.push(("delete".into(), Box::new(|a| a.pending_delete = Some(crate::confirm_delete::Doomed::Workspace("Mine".into())))));
    all.push((
        "quit while working".into(),
        Box::new(|a| {
            let ctx = a.ctx.clone();
            assert!(a.control_request("JOB testslow 30000", &ctx).starts_with("OK"));
            a.quit.asking = true;
        }),
    ));
    for (name, open) in all {
        let scratch = Scratch::new("dialog-place");
        let mut app = with_tone(&scratch);
        settle(&mut app);
        let before = windows(&app);
        open(&mut app);
        settle(&mut app);
        let (_, rect) = opened(&app, &before);
        let screen = Rect::from_min_size(Pos2::ZERO, SCREEN);
        assert!(screen.contains_rect(rect), "{name}: {rect:?}");
        assert!(centred(rect), "{name}: {rect:?}");
    }
}
