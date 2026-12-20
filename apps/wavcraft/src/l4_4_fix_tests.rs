//! L4.4 fix (locked): `FILLERS remove` goes through `transcript::delete_fillers`, so a repeated
//! index such as `0,0` removes one filler and reports `removed=1`; trailing arguments are refused
//! with the usage line and change nothing.
//!
//! The helpers are copied from l4_4_fillers_tests.rs, driven the same way through the real
//! window's `control_request` on eframe's headless context.

#[path = "l4_4_fix_tests/cases.rs"]
mod cases;
#[path = "l4_4_fix_tests/fixture.rs"]
mod fixture;

pub(super) use super::*;
use std::path::{Path, PathBuf};
use std::time::Instant;

use fixture::{FRAMES, words, write_wav};
pub(super) use wavcraft_core::transcript::{self, Transcript, Word};

/// A fresh scratch folder for one test.
pub(super) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-l4-4-fix-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// A window with no settings or recent-files file, its session folder under `dir`.
pub(super) fn window(dir: &Path) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// Run frames until nothing is opening, saving, queued or rebuilding.
pub(super) fn settle(app: &mut WaveApp) {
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
pub(super) fn field(answer: &str, key: &str) -> String {
    answer.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

/// Queries the current History step count from `STATE`.
pub(super) fn steps(app: &mut WaveApp) -> usize {
    let state = ask(app, "STATE");
    field(&state, "steps").parse().expect("STATE steps")
}

/// Queries the current document frame count from `STATE`.
pub(super) fn frames(app: &mut WaveApp) -> u64 {
    let state = ask(app, "STATE");
    field(&state, "frames").parse().expect("STATE frames")
}

/// Open `wav` (with its sidecar) through the app.
pub(super) fn open(app: &mut WaveApp, wav: &Path) {
    assert_eq!(ask(app, &format!("OPEN {}", wav.display())), "OK", "OPEN {}", wav.display());
    assert_eq!(ask(app, "LASTERROR"), "OK -", "opening {}", wav.display());
}

/// Write the 30 s file and its sidecar, return the window with the file open.
pub(super) fn opened(name: &str) -> (PathBuf, WaveApp) {
    let dir = scratch(name);
    let wav = dir.join("episode.wav");
    write_wav(&wav);
    transcript::save_beside(&wav, &words()).expect("write the sidecar");
    let mut app = window(&dir);
    open(&mut app, &wav);
    assert_eq!(frames(&mut app), u64::from(FRAMES), "the 30 s file is open");
    (dir, app)
}
