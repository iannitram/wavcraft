//! M1.3 tests: the face lives in the window's app state, loaded from the setting, and the `FACE`
//! control verb switches it, writes the setting and shows it in `STATE`.
//!
//! Hook-up, in apps/wavcraft/src/app.rs: `#[cfg(test)] #[path = "m1_face_tests.rs"] mod m1_face_tests;`

use super::*;
use wavcraft_core::{AudioBuffer, Document};

#[path = "m1_face_tests/check_and_publish.rs"]
mod check_and_publish;
#[path = "m1_face_tests/draw.rs"]
mod draw;
#[path = "m1_face_tests/record_and_clean.rs"]
mod record_and_clean;
#[path = "m1_face_tests/step_bar.rs"]
mod step_bar;

/// A folder for one test, removed when it ends. Declare it before the window.
pub(super) struct Scratch(pub(super) PathBuf);

impl Scratch {
    /// Creates an isolated temporary folder for one test case.
    pub(super) fn new(name: &str) -> Scratch {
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
pub(super) fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = Some(scratch.0.join("settings.txt"));
    app.recent_path = None;
    app
}

/// One control line, as the channel's reader would run it.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// A `key=value` field of a control answer.
pub(super) fn field(answer: &str, key: &str) -> String {
    answer.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

/// Wait until any in-flight waveform rebuild finishes.
pub(super) fn finish(app: &mut WaveApp) {
    while app.rebuilding.is_some() {
        app.finish_rebuild();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// A podcast window with a 1000-frame document open and frames 100 to 200 selected.
pub(super) fn a_podcast_window_with_a_selection(scratch: &Scratch) -> WaveApp {
    let mut app = a_window(scratch);
    let ctx = app.ctx.clone();
    assert!(ask(&mut app, "FACE podcast").starts_with("OK"), "FACE podcast: the window must be in podcast");
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 1_000]] }).expect("a 1000 frame document").state;
    app.add_document(state, &ctx);
    finish(&mut app);
    assert!(ask(&mut app, "SELECT 100 200").starts_with("OK"), "SELECT 100 200");
    assert_eq!(field(&ask(&mut app, "STATE"), "frames"), "1000", "the document has 1000 frames");
    app
}

/// Pump background jobs (open, save, rebuild, check) until idle.
pub(super) fn settle_all(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let mut frame = eframe::Frame::_new_kittest();
        <WaveApp as eframe::App>::logic(app, &ctx, &mut frame);
        app.check_run.poll();
        let state = ask(app, "STATE");
        let check = ask(app, "CHECK state");
        if field(&state, "busy") == "0" && field(&check, "running") != "1" && !app.matcher.animating() {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "timed out waiting for idle: state={state} check={check}");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
