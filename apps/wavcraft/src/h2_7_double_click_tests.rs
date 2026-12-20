//! Tests for H2.7: a double-click on a Markers row goes to the marker. The playhead moves to it and
//! a range marker's span becomes the selection. The control line `MARKER select <i>` does the same.
//! A single click only picks the row and leaves the selection as it was.
//!
//! These run on the headless window (`WaveApp::new` on eframe's headless creation context) with the
//! silent output: a subprocess receives `WAVCRAFT_NO_AUDIO=1` before its threads start, so the
//! test never plays through a real device.
use std::process::Command;
use std::time::{Duration, Instant};

pub(super) use super::*;
use wavcraft_core::{AudioBuffer, Document};

#[path = "h2_7_double_click_tests/double_click.rs"]
mod double_click;
#[path = "h2_7_double_click_tests/marker_type.rs"]
mod marker_type;

/// A folder for one test, removed when it ends. Declare it before the window, so the window (and
/// its session store inside) is dropped first.
pub(super) struct Scratch(PathBuf);

impl Scratch {
    /// Create a clean scratch folder for a marker test.
    pub(super) fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-h2.7-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    /// Remove the scratch directory and its contents.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The window as the program builds it, with its session folder in `scratch`. Its settings file and
/// recent-files list are cut loose at once, so nothing a test does is written to the user's own.
pub(super) fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    assert!(app.sessions.path.starts_with(&scratch.0), "the window's sessions are in the scratch folder, not {}", app.sessions.path.display());
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// Three seconds of 48 kHz audio, opened in the window.
pub(super) fn three_seconds(app: &mut WaveApp, ctx: &egui::Context) {
    let n = 3 * 48_000;
    let audio = AudioBuffer { sample_rate: 48_000, channels: vec![(0..n).map(|i| (i % 100) as f32 / 100.0).collect()] };
    let state = Document::from_buffer(audio).expect("a 3 s document").state;
    app.add_document(state, ctx);
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.rebuilding.is_some() && Instant::now() < deadline {
        app.finish_rebuild();
        if app.rebuilding.is_some() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    assert!(app.rebuilding.is_none(), "the document finished opening");
    assert_eq!(app.doc.as_ref().map(|d| d.frames()), Some(n), "the document is 3 s");
}

/// Runs this test again in a child process with the silent sink, so the audio threads never touch a
/// real device. The caller returns right after this.
pub(super) fn rerun_silent(child_mod: &str, test: &str) {
    let status = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", &format!("app::h2_7_double_click_tests::{child_mod}::{test}"), "--nocapture"])
        .env("WAVCRAFT_NO_AUDIO", "1")
        .status()
        .expect("run the headless marker test with silent output");
    assert!(status.success(), "the headless marker test passed");
}

/// A 3 s document with one range marker at 1.000..2.000 s (48_000..96_000 frames), made the way the
/// control channel makes markers. Returns the window and its context.
pub(super) fn open_with_marker(scratch: &Scratch) -> (WaveApp, egui::Context) {
    let mut app = a_window(scratch);
    let ctx = app.ctx.clone();
    three_seconds(&mut app, &ctx);
    assert!(app.control_request("SELECT 48000 96000", &ctx).starts_with("OK"));
    assert!(app.control_request("ACTION marker.add", &ctx).starts_with("OK"));
    assert_eq!(marker_spans(&app), vec![(48_000, 96_000)], "the marker starts at 1.000..2.000 s");
    (app, ctx)
}

/// The open document's markers as (start, end) pairs, in order.
pub(super) fn marker_spans(app: &WaveApp) -> Vec<(u64, u64)> {
    app.editor.as_ref().expect("the document is open").history.current().markers().iter().map(|m| (m.start, m.end)).collect()
}

/// The number of history steps and the label of the step Undo would take back.
pub(super) fn steps_and_undo(app: &WaveApp) -> (usize, Option<String>) {
    let e = app.editor.as_ref().expect("the document is open");
    (e.history.steps().len(), e.history.undo_label().map(|label| label.to_string()))
}
