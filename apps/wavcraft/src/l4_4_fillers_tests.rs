//! L4.4 (locked): the `FILLERS` control verb lists the fillers and pauses of the open
//! transcript, removes fillers as one History step ("Remove Fillers"), and shortens pauses to a
//! kept length as one History step ("Shorten Pauses").
//!
//! Driven through the real window's `control_request` on eframe's headless context, the way
//! l1_12_sidecar_tests.rs does it: a 30 s 48 kHz file is written with a transcript sidecar of
//! three fillers and one 2.0 s pause, then opened with `OPEN` (not through the verb under test).

#[path = "l4_4_fillers_tests/cases.rs"]
mod cases;
#[path = "l4_4_fillers_tests/fixture.rs"]
mod fixture;

pub(super) use super::*;
use std::path::{Path, PathBuf};
use std::time::Instant;

use wavcraft_core::transcript;

use fixture::FRAMES;

/// A window with no settings or recent-files file, its session folder under `dir`.
fn window(dir: &Path) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// Run frames until nothing is opening, saving, queued or rebuilding.
fn settle(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.finish_saving(ui.ctx());
            app.pump_open_queue(ui.ctx());
            app.finish_rebuild();
        });
        output.textures_delta.clear();
        if app.opening.is_none() && app.saving.is_none() && app.open_queue.is_empty() && !app.open_after_save && app.rebuilding.is_none() {
            return;
        }
        assert!(Instant::now() < deadline, "the window did not settle");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// One control line, then frames until the window settles.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    settle(app);
    answer
}

/// A `key=value` field of a control answer.
fn field(answer: &str, key: &str) -> String {
    answer.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

/// The current History step count from `STATE`.
pub(super) fn steps(app: &mut WaveApp) -> usize {
    let state = ask(app, "STATE");
    field(&state, "steps").parse().expect("STATE steps")
}

/// The current document frame count from `STATE`.
pub(super) fn frames(app: &mut WaveApp) -> u64 {
    let state = ask(app, "STATE");
    field(&state, "frames").parse().expect("STATE frames")
}

/// Open `wav` (with its sidecar) through the app.
fn open(app: &mut WaveApp, wav: &Path) {
    assert_eq!(ask(app, &format!("OPEN {}", wav.display())), "OK", "OPEN {}", wav.display());
    assert_eq!(ask(app, "LASTERROR"), "OK -", "opening {}", wav.display());
}

/// Write the 30 s file and its sidecar, return the window with the file open.
pub(super) fn opened(name: &str) -> (PathBuf, WaveApp) {
    let dir = fixture::scratch(name);
    let wav = dir.join("episode.wav");
    fixture::write_wav(&wav);
    transcript::save_beside(&wav, &fixture::words()).expect("write the sidecar");
    let mut app = window(&dir);
    open(&mut app, &wav);
    assert_eq!(frames(&mut app), u64::from(FRAMES), "the 30 s file is open");
    (dir, app)
}
