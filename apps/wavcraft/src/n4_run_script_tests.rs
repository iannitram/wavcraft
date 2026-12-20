//! N4.5: the `RUN_SCRIPT <path>` control verb on the real window code (`WaveApp::control_request`, on
//! eframe's headless creation context): a script is one undo step, and a bad line puts everything back.
//!
//! Hook-up, in apps/wavcraft/src/app.rs: `#[cfg(test)] #[path = "n4_run_script_tests.rs"] mod n4_run_script_tests;`

use super::*;

/// Frames in the source file.
pub(super) const FRAMES: usize = 10_000;

pub(super) use wavcraft_automation::Backend;
pub(super) use wavcraft_automation::headless::Headless;

use wav_io::{source_samples, write_wav};

/// A folder for one test, removed when it ends. Declare it before the window.
pub(super) struct Scratch(PathBuf);

impl Scratch {
    /// Create a fresh scratch directory for the named test.
    pub(super) fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-n4-run-script-{}-{name}", std::process::id()));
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

/// Construct a headless `WaveApp` isolated in `scratch`.
pub(super) fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// One control line, as the channel's reader would run it.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// Run frames until nothing is opening, saving or queued.
pub(super) fn settle(app: &mut WaveApp) {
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

/// The text of `key=` in a STATE answer (up to the next space).
pub(super) fn field(answer: &str, key: &str) -> String {
    let pat = format!(" {key}=");
    let from = answer.find(&pat).map_or(answer.len(), |i| i + pat.len());
    answer[from..].split(' ').next().unwrap_or("").to_string()
}

/// How many History steps STATE reports.
pub(super) fn steps(app: &mut WaveApp) -> usize {
    field(&ask(app, "STATE"), "steps").parse().expect("steps is a number")
}

/// Write source.wav in the scratch folder and open it.
pub(super) fn open(app: &mut WaveApp, scratch: &Scratch) -> PathBuf {
    let path = scratch.0.join("source.wav");
    write_wav(&path, &source_samples());
    assert_eq!(ask(app, &format!("OPEN {}", path.display())), "OK");
    settle(app);
    path
}

/// A script file in the scratch folder.
pub(super) fn script(scratch: &Scratch, name: &str, lines: &[&str]) -> PathBuf {
    let path = scratch.0.join(name);
    std::fs::write(&path, lines.join("\n")).expect("write the script");
    path
}

#[path = "n4_run_script_tests/errors_and_parity.rs"]
mod errors_and_parity;
#[path = "n4_run_script_tests/menu_and_undo.rs"]
mod menu_and_undo;
#[path = "n4_run_script_tests/wav_io.rs"]
mod wav_io;
