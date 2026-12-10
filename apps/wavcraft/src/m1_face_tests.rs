//! M1.3 tests: the face lives in the window's app state, loaded from the setting, and the `FACE`
//! control verb switches it, writes the setting and shows it in `STATE`.
//!
//! Hook-up, in apps/wavcraft/src/app.rs: `#[cfg(test)] #[path = "m1_face_tests.rs"] mod m1_face_tests;`

use super::*;
use wavcraft_core::{AudioBuffer, Document};

/// A folder for one test, removed when it ends. Declare it before the window.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-m1-face-{}-{name}", std::process::id()));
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

/// The window as the program builds it, with its settings file and session folder in `scratch`.
fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = Some(scratch.0.join("settings.txt"));
    app.recent_path = None;
    app
}

/// One control line, as the channel's reader would run it.
fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// A `key=value` field of a control answer.
fn field(answer: &str, key: &str) -> String {
    answer.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

fn finish(app: &mut WaveApp) {
    while app.rebuilding.is_some() {
        app.finish_rebuild();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn switching_face_leaves_document_selection_and_history_unchanged() {
    let scratch = Scratch::new("switch");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();

    // A 1000-frame document, then a delete of frames 100 to 200.
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 1_000]] }).expect("a 1000 frame document").state;
    app.add_document(state, &ctx);
    finish(&mut app);
    assert!(ask(&mut app, "SELECT 100 200").starts_with("OK"));
    assert!(ask(&mut app, "ACTION edit.delete").starts_with("OK"));
    finish(&mut app);

    let before = ask(&mut app, "STATE");
    let (cursor, steps, selection, frames) =
        (field(&before, "cursor"), field(&before, "steps"), field(&before, "selection"), field(&before, "frames"));
    assert!(!frames.is_empty() && !steps.is_empty(), "the delete left a state to compare: {before}");

    let switched = ask(&mut app, "FACE podcast");
    assert_eq!(switched, "OK face=podcast", "FACE podcast: {switched}");
    let podcast = ask(&mut app, "STATE");
    assert_eq!(field(&podcast, "face"), "podcast", "STATE shows the podcast face: {podcast}");
    let saved = std::fs::read_to_string(scratch.0.join("settings.txt")).expect("the settings file");
    assert!(saved.contains("face = podcast"), "switching writes the setting: {saved}");

    assert_eq!(ask(&mut app, "FACE studio"), "OK face=studio");
    let after = ask(&mut app, "STATE");
    assert_eq!(field(&after, "face"), "studio", "STATE shows the studio face again: {after}");
    assert_eq!(field(&after, "cursor"), cursor, "the history cursor is unchanged: {after}");
    assert_eq!(field(&after, "steps"), steps, "the history steps are unchanged: {after}");
    assert_eq!(field(&after, "selection"), selection, "the selection is unchanged: {after}");
    assert_eq!(field(&after, "frames"), frames, "the frame count is unchanged: {after}");
}
