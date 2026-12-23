//! Unsaved Multitrack session changes are asked about before the window closes and before another
//! session takes their place.

use std::path::{Path, PathBuf};

use super::Answer;
use crate::app::WaveApp;
use crate::multitrack_ui::Replace;

/// A folder for one test, removed when it ends. Declare it before the window.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-session-prompt-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// Whether a frame with a viewport `Close` event in its input held the close back.
fn close_is_held(app: &mut WaveApp) -> bool {
    let ctx = app.ctx.clone();
    let mut input = egui::RawInput::default();
    input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    let mut output = ctx.run_ui(input, |ui| {
        app.close_prompt(ui.ctx());
        app.session_prompt(ui.ctx());
    });
    output.textures_delta.clear();
    output.viewport_output.values().flat_map(|v| v.commands.iter()).any(|c| matches!(c, egui::ViewportCommand::CancelClose))
}

/// Draw some frames of the whole window.
fn draw(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    for _ in 0..3 {
        let input =
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        output.textures_delta.clear();
    }
}

fn add_a_track(app: &mut WaveApp) {
    app.mtv.mt.as_mut().expect("a session").add_track(Some("Extra"), 2).expect("a track");
}

/// Save the open session to `path` through the control verb.
fn save(app: &mut WaveApp, path: &Path) {
    let answer = app.mtv.control("SESSION", &format!("save \"{}\"", path.display()), None);
    assert!(answer.starts_with("OK"), "{answer}");
}

#[test]
fn an_untouched_or_saved_session_closes_without_a_prompt() {
    let scratch = Scratch::new("clean");
    let mut app = a_window(&scratch);
    app.mtv.ensure_session();
    app.mtv.show = true;
    draw(&mut app);
    assert!(!close_is_held(&mut app), "the default session has nothing to lose, drawn or not");

    add_a_track(&mut app);
    save(&mut app, &scratch.0.join("s.wcsession"));
    let mt = app.mtv.mt.as_mut().expect("a session");
    mt.set_playhead(3.0).expect("a playhead");
    mt.set_selection(1.0, 2.0).expect("a selection");
    assert!(!close_is_held(&mut app), "moving the playhead or selecting is not a change");
}

#[test]
fn closing_with_session_changes_asks_first_and_dont_save_closes() {
    let scratch = Scratch::new("close");
    let mut app = a_window(&scratch);
    app.mtv.ensure_session();
    add_a_track(&mut app);

    assert!(close_is_held(&mut app));
    assert_eq!(app.mtv.replacing, Some(Replace::Quit));

    let ctx = app.ctx.clone();
    app.answer_session_prompt(Answer::Cancel, &ctx);
    assert!(app.mtv.replacing.is_none() && !app.allow_close && app.mtv.has_unsaved_changes(), "Cancel keeps everything");

    assert!(close_is_held(&mut app));
    app.answer_session_prompt(Answer::Discard, &ctx);
    assert!(!close_is_held(&mut app) && app.mtv.replacing.is_none(), "Don't Save lets the window close");
}

#[test]
fn save_in_the_prompt_writes_the_session_file_and_then_opens_the_other_one() {
    let scratch = Scratch::new("open");
    let mut app = a_window(&scratch);
    let (first, other) = (scratch.0.join("first.wcsession"), scratch.0.join("other.wcsession"));
    app.mtv.ensure_session();
    save(&mut app, &other);
    let answer = app.mtv.control("SESSION", "new First", None);
    assert!(answer.starts_with("OK"), "{answer}");
    save(&mut app, &first);
    add_a_track(&mut app);

    app.open_multitrack_session(&other);
    assert_eq!(app.mtv.session_name(), "First", "the open waits for the answer");
    assert_eq!(app.mtv.replacing, Some(Replace::Open(other.clone())));

    let ctx = app.ctx.clone();
    app.answer_session_prompt(Answer::Save, &ctx);
    assert_ne!(app.mtv.session_name(), "First", "the other session is open: {:?}", app.error);
    assert!(!app.mtv.has_unsaved_changes(), "a session just opened is clean");
    app.open_multitrack_session(&first);
    assert_eq!(app.mtv.mt.as_ref().expect("a session").track_count(), 1, "Save wrote the added track");
}

#[test]
fn a_new_session_over_changes_asks_first_and_a_scripted_open_does_not() {
    let scratch = Scratch::new("new");
    let mut app = a_window(&scratch);
    let saved = scratch.0.join("saved.wcsession");
    app.mtv.ensure_session();
    save(&mut app, &saved);
    add_a_track(&mut app);

    app.mtv.request_new_session();
    assert_eq!(app.mtv.replacing, Some(Replace::NewSession));

    let ctx = app.ctx.clone();
    app.answer_session_prompt(Answer::Cancel, &ctx);
    app.scripted_open(saved, &ctx);
    assert!(app.mtv.replacing.is_none());
    assert_eq!(app.mtv.mt.as_ref().expect("a session").track_count(), 6, "the script's open replaced the session");
}

#[test]
fn the_settings_the_file_holds_are_changes_and_the_view_is_not() {
    let scratch = Scratch::new("settings");
    let mut app = a_window(&scratch);
    app.mtv.ensure_session();
    let edit = |app: &mut WaveApp| app.mtv.mt.as_mut().expect("a session").session.edit.clone();
    let start = edit(&mut app);
    let put = |app: &mut WaveApp, e| app.mtv.mt.as_mut().expect("a session").session.edit = e;

    let mut view = start.clone();
    view.playhead = 9;
    view.zoom.samples_per_px = 3.0;
    view.tool = wavcraft_core::multitrack::soundcraft_model::Tool::Zoom;
    put(&mut app, view);
    assert!(!app.mtv.has_unsaved_changes(), "where the user is looking is not a change");

    type Change = fn(&mut wavcraft_core::multitrack::soundcraft_model::EditState);
    let changes: [(&str, Change); 7] = [
        ("loop playback", |e| e.loop_playback = !e.loop_playback),
        ("linked edits", |e| e.link_track_edit = !e.link_track_edit),
        ("rulers", |e| e.rulers.push("extra".into())),
        ("counter", |e| e.sub_counter = if e.sub_counter.is_some() { None } else { Some(e.main_counter) }),
        ("pre-roll", |e| e.pre_roll += 480),
        ("grid lines", |e| e.grid_lines = !e.grid_lines),
        ("a view flag", |e| e.set_flag("waveform.rectified", true)),
    ];
    for (what, change) in changes {
        let mut changed = start.clone();
        change(&mut changed);
        put(&mut app, changed);
        assert!(app.mtv.has_unsaved_changes(), "{what}");
    }
}

#[test]
fn dont_save_stops_a_recording_before_another_session_opens() {
    let scratch = Scratch::new("recording");
    let mut app = a_window(&scratch);
    let other = scratch.0.join("other.wcsession");
    app.mtv.ensure_session();
    save(&mut app, &other);
    app.mtv.record_stand_in(&scratch.0.join("takes"));

    let refused = app.mtv.control("SESSION", &format!("open \"{}\"", other.display()), None);
    assert!(refused.starts_with("ERR") && refused.contains("stop it first"), "{refused}");

    app.open_multitrack_session(&other);
    assert_eq!(app.mtv.replacing, Some(Replace::Open(other.clone())));
    let ctx = app.ctx.clone();
    app.answer_session_prompt(Answer::Discard, &ctx);
    assert!(!app.mtv.is_recording(), "the recorder is stopped");
    assert!(app.error.is_none(), "{:?}", app.error);
    assert!(!app.mtv.has_unsaved_changes(), "and the other session is open and clean");
}

#[test]
fn a_cancelled_save_dialog_keeps_the_error_already_shown() {
    let scratch = Scratch::new("cancelled");
    let mut app = a_window(&scratch);
    app.mtv.ensure_session();
    add_a_track(&mut app);
    app.error = Some("the app's error".into());
    app.mtv.message = Some("an old Multitrack message".into());
    app.mtv.request_new_session();

    // The session has no file yet, so Save asks for one, and a test's dialog is cancelled.
    let ctx = app.ctx.clone();
    app.answer_session_prompt(Answer::Save, &ctx);
    assert_eq!(app.error.as_deref(), Some("the app's error"));
    assert_eq!(app.mtv.message.as_deref(), Some("an old Multitrack message"));
    assert!(app.mtv.replacing.is_none() && app.mtv.has_unsaved_changes(), "nothing was replaced");
}
