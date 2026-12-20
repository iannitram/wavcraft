//! Tests for M2.4: the navigator paints each column of the Episode Map in its class colour
//! (silence, speech or loud, from `episode_map::columns`), and the `EPISODEMAP` control verb
//! reports how many columns each class has.
//!
//! `the_map_shows_markers` is M2.5: the same map with the markers of the open document drawn on it
//! (a tick at `episode_map::pin_x` for a point, a span at `episode_map::span_x` for a range), and
//! `EPISODEMAP` reporting `markers=` and `ticks=`.
//!
//! The test runs on the headless window (`WaveApp::new` on eframe's headless creation context)
//! with the silent output: a subprocess receives `WAVCRAFT_NO_AUDIO=1` before its threads start,
//! so the test never plays through a real device.
use std::process::Command;
use std::time::{Duration, Instant};

use super::*;

/// A folder for one test, removed when it ends. Declare it before the window, so the window (and
/// its session store inside) is dropped first.
pub(super) struct Scratch(PathBuf);

impl Scratch {
    /// Create a fresh scratch directory for the named test.
    pub(super) fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-m2.4-{}-{name}", std::process::id()));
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

/// One control line, as the channel's reader would run it.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// A `key=value` field of a control answer.
pub(super) fn field(answer: &str, key: &str) -> String {
    answer.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

/// Run frames until nothing is opening, saving or queued.
pub(super) fn settle(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + Duration::from_secs(60);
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
        assert!(Instant::now() < deadline, "the open did not settle");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// One frame of the navigator, on a 1400 x 800 screen: the Episode Map is painted and its pins
/// are recorded for `EPISODEMAP`.
pub(super) fn draw_map(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.navigator(ui));
    output.textures_delta.clear();
}

#[path = "m2_map_tests/classes_and_markers.rs"]
mod classes_and_markers;
#[path = "m2_map_tests/finding_pins.rs"]
mod finding_pins;
#[path = "m2_map_tests/wav_fixtures.rs"]
mod wav_fixtures;
