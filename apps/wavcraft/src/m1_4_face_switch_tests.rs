//! M1.4 locked tests: the View menu's Studio and Podcast radio entries and the toolbar's two-way
//! face switch. The builder must route both through these exact ACTION names:
//!
//!     ACTION view.face.studio
//!     ACTION view.face.podcast
//!
//! Choosing Podcast makes STATE contain `face=podcast`, choosing Studio switches back to
//! `face=studio`, the choice survives a new window on the same settings path, and an unknown face
//! action changes nothing.

use super::*;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// A fresh scratch folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-m1-4-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// A window with its settings file in `dir` (saving the face needs a settings path, as in m1_face_tests.rs) and no recent-files file, its session folder under `dir`.
fn window(dir: &Path) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = Some(dir.join("settings.txt"));
    app.recent_path = None;
    app
}

/// A window that reads and writes the settings file at `path`. `WaveApp::new` only knows the
/// system's own settings path, so the file is read through the app's reload once the path is set,
/// which is what a start on that settings file does (M1.3 loads the face in `WaveApp::new`).
fn window_on_settings(dir: &Path, path: &Path) -> WaveApp {
    let mut app = window(dir);
    app.settings_path = Some(path.to_path_buf());
    app.reload_settings();
    // `WaveApp::new` takes the face from the settings it loads (app.rs `face: settings.face`); `reload_settings` does not, so do the same here.
    app.face = app.settings.face;
    app
}

/// Run frames until nothing is opening, saving or queued.
fn settle(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.finish_saving(ui.ctx());
            app.pump_open_queue(ui.ctx());
        });
        output.textures_delta.clear();
        if app.opening.is_none() && app.saving.is_none() && app.open_queue.is_empty() && !app.open_after_save {
            return;
        }
        assert!(Instant::now() < deadline, "the window did not settle");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// One control line, then frames until the window settles.
fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    settle(app);
    answer
}

/// A `key=value` field of a control answer.
fn field(answer: &str, key: &str) -> String {
    answer.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

/// The face `STATE` reports.
fn state_face(app: &mut WaveApp) -> String {
    field(&ask(app, "STATE"), "face")
}

#[test]
fn choosing_podcast_makes_the_state_podcast() {
    // Catches: the View menu's Podcast entry not switching the face (`face=studio`).
    let dir = scratch("podcast");
    let mut app = window(&dir);
    let answer = ask(&mut app, "ACTION view.face.podcast");
    assert!(!answer.starts_with("ERR"), "ACTION view.face.podcast: {answer}");
    assert_eq!(state_face(&mut app), "podcast", "STATE after choosing Podcast");
}

#[test]
fn choosing_studio_switches_back() {
    // Catches: Studio not offered as an action (only Podcast), or the switch being one-way.
    let dir = scratch("studio");
    let mut app = window(&dir);
    let podcast = ask(&mut app, "ACTION view.face.podcast");
    assert!(!podcast.starts_with("ERR"), "ACTION view.face.podcast: {podcast}");
    assert_eq!(state_face(&mut app), "podcast");
    let studio = ask(&mut app, "ACTION view.face.studio");
    assert!(!studio.starts_with("ERR"), "ACTION view.face.studio: {studio}");
    assert_eq!(state_face(&mut app), "studio", "STATE after choosing Studio again");
}

#[test]
fn the_choice_survives_a_restart_on_the_same_settings_path() {
    // Catches: the action switching the face in memory but not writing the setting, or the next
    // window not applying the face it reads back from the settings file.
    let dir = scratch("restart");
    let settings = dir.join("settings.txt");
    let mut app = window_on_settings(&dir, &settings);
    let answer = ask(&mut app, "ACTION view.face.podcast");
    assert!(!answer.starts_with("ERR"), "ACTION view.face.podcast: {answer}");
    assert_eq!(state_face(&mut app), "podcast");
    drop(app);

    let mut again = window_on_settings(&dir, &settings);
    assert_eq!(state_face(&mut again), "podcast", "a new window on the same settings path keeps the face");
}

#[test]
fn an_unknown_face_action_changes_nothing() {
    // Catches: an unknown face action treated as a switch (the face must stay where it was).
    let dir = scratch("unknown");
    let mut app = window(&dir);
    let known = ask(&mut app, "ACTION view.face.podcast");
    assert!(!known.starts_with("ERR"), "ACTION view.face.podcast: {known}");
    assert_eq!(state_face(&mut app), "podcast");
    let unknown = ask(&mut app, "ACTION view.face_concert");
    assert!(unknown.starts_with("ERR"), "an unknown face action is refused: {unknown}");
    assert_eq!(state_face(&mut app), "podcast", "an unknown face action leaves the face alone");
}
