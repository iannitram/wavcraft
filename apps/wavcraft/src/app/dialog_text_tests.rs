//! The smaller dialog fixes of the design audit (dialogs-19 to dialogs-24): plurals, titles,
//! one spelling, group widths, the order of a label and its value, and long paths.

use std::path::PathBuf;

use super::dialog_tests::{opened, windows};
use super::ux_probe_tests::{Scratch, at, settle, texts, with_tone};
use super::*;

/// The text of a Preferences page, drawn a few times in a bare window.
fn page(app: &mut WaveApp, page: PrefPage) -> Vec<(String, egui::Rect, Color32)> {
    let ctx = egui::Context::default();
    let mut last = Vec::new();
    for _ in 0..3 {
        let screen_rect = Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 700.0)));
        let mut action = None;
        let mut out = ctx.run_ui(egui::RawInput { screen_rect, ..Default::default() }, |ui| app.preferences_page(ui, page, &mut action));
        out.textures_delta.clear();
        last = texts(&out.shapes);
    }
    last
}

#[test]
fn one_session_is_not_sessions() {
    let scratch = Scratch::new("dialog-plural");
    let mut app = with_tone(&scratch);
    app.prefs_usage = Some(wavcraft_core::sessions::Usage { sessions: 1, ..Default::default() });
    let drawn = page(&mut app, PrefPage::MediaCache);
    assert!(drawn.iter().any(|(t, ..)| t.starts_with("1 session using ")), "{drawn:?}");
}

#[test]
fn every_title_is_in_title_case_and_the_spelling_is_one() {
    let scratch = Scratch::new("dialog-titles");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    // The History step the marker colours leave.
    for line in ["ACTION marker.add", "MARKER color 0 1"] {
        let answer = app.control_request(line, &ctx);
        assert!(answer.starts_with("OK"), "{line}: {answer}");
    }
    let state = app.control_request("STATE", &ctx);
    assert!(state.contains("undo=Marker Color"), "{state}");
    app.close_doc().expect("it asks");
    assert!(app.control_request("ACTION view.time_display.custom", &ctx).starts_with("OK"));
    let drawn = texts(&settle(&mut app));
    for title in ["Unsaved Changes", "Custom Frame Rate"] {
        at(&drawn, title);
    }
    assert_eq!(tr("dialog.recovery"), "Recover Unsaved Work");
    let drawn = page(&mut app, PrefPage::Appearance);
    assert!(!drawn.iter().any(|(t, ..)| t.to_lowercase().contains("colour")), "{drawn:?}");
}

#[test]
fn a_loudness_row_is_its_label_then_its_value() {
    let scratch = Scratch::new("dialog-loudness");
    let mut app = with_tone(&scratch);
    let drawn = page(&mut app, PrefPage::Loudness);
    let label = at(&drawn, "Default loudness target:");
    let value = drawn.iter().find(|(t, ..)| t.ends_with("LUFS")).expect("the value").1;
    assert!(label.right() < value.left(), "{label:?} {value:?}");
}

#[test]
fn a_long_folder_is_cut_in_the_middle() {
    let scratch = Scratch::new("dialog-path");
    let mut app = with_tone(&scratch);
    let long: PathBuf = ["start", &"middle".repeat(40), "the-end"].iter().collect();
    app.sessions.path = long.clone();
    let drawn = page(&mut app, PrefPage::MediaCache);
    let shown = &drawn.iter().find(|(t, ..)| t.starts_with("start")).expect("the folder").0;
    assert!(shown.contains('…') && shown.ends_with("the-end") && shown.len() < long.display().to_string().len(), "{shown}");
    assert!(drawn.iter().all(|(_, r, _)| r.right() < 700.0), "the page is not widened: {drawn:?}");
}

#[test]
fn a_long_recordings_folder_is_cut_in_the_middle() {
    let scratch = Scratch::new("dialog-recordings");
    let mut app = with_tone(&scratch);
    let long: PathBuf = ["start", &"middle".repeat(40), "the-end"].iter().collect();
    app.settings.recordings_folder = Some(long);
    let drawn = page(&mut app, PrefPage::PlaybackRecording);
    let shown = &drawn.iter().find(|(t, ..)| t.starts_with("start")).expect("the folder").0;
    assert!(shown.contains('…') && shown.ends_with("the-end"), "{shown}");
}

#[test]
fn the_take_folder_is_one_line_of_its_own() {
    let scratch = Scratch::new("dialog-take");
    let mut app = with_tone(&scratch);
    let long: PathBuf = ["start", &"middle".repeat(40), "the end"].iter().collect();
    app.settings.recordings_folder = Some(long);
    app.rec.dialog = Some(app.rec.start_format(Some(2)));
    let drawn = texts(&settle(&mut app));
    let (shown, rect, _) = drawn.iter().find(|(t, ..)| t.starts_with("start")).expect("the folder, on its own");
    assert!(shown.contains('…') && shown.ends_with("the end"), "{shown}");
    assert!(rect.height() < 24.0, "on one line: {rect:?}");
}

/// Every outlined rectangle in `shape`.
fn outlines(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
    match shape {
        egui::Shape::Vec(v) => v.iter().for_each(|s| outlines(s, out)),
        egui::Shape::Rect(r) if r.stroke.width > 0.0 => out.push(r.rect),
        _ => {}
    }
}

#[test]
fn a_framed_group_on_its_own_line_is_as_wide_as_the_dialog() {
    for effect in ["amplify", "channel_mixer", "delay", "flanger", "pitch_shift", "graphic_eq"] {
        let scratch = Scratch::new("dialog-group");
        let mut app = with_tone(&scratch);
        settle(&mut app);
        let before = windows(&app);
        let ctx = app.ctx.clone();
        assert!(app.control_request(&format!("EFFECT_DIALOG {effect}"), &ctx).starts_with("OK"));
        let shapes = settle(&mut app);
        let (_, rect) = opened(&app, &before);
        let mut boxes = Vec::new();
        shapes.iter().for_each(|s| outlines(&s.shape, &mut boxes));
        let inside = |r: &&egui::Rect| r.width() > 150.0 && rect.shrink(2.0).contains_rect(**r);
        let right = boxes.iter().filter(inside).map(|r| r.right()).fold(0.0_f32, f32::max);
        assert!(rect.right() - right < 16.0, "{effect}: the group ends at {right}, the dialog at {}", rect.right());
    }
}
