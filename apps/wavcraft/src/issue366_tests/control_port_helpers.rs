//! Shared headless-window and WAV fixture helpers for the #366 control-port tests.

use super::super::*;

/// A folder for one test, removed when it ends. Declare it before the window.
pub(super) struct Scratch(pub(super) PathBuf);

impl Scratch {
    /// Creates an isolated temporary folder for one test case.
    pub(super) fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-issue366-{}-{name}", std::process::id()));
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

/// A mono 16-bit 44.1 kHz WAV of `frames` silent frames.
pub(super) fn write_wav(path: &Path, frames: u32) {
    let data = frames * 2;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&44_100u32.to_le_bytes());
    b.extend_from_slice(&88_200u32.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    b.resize(b.len() + data as usize, 0);
    std::fs::write(path, b).expect("a WAV file");
}

/// Build a headless window whose settings and recent-files paths are detached.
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

/// A `key=value` field of a STATE answer.
pub(super) fn field(state: &str, key: &str) -> String {
    state.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

/// Run `n` frames of the open queue's pump.
pub(super) fn frames(app: &mut WaveApp, n: usize) {
    let ctx = app.ctx.clone();
    for _ in 0..n {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.pump_open_queue(ui.ctx());
        });
        output.textures_delta.clear();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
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
        assert!(Instant::now() < deadline, "the open did not settle");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// File A (100 frames) open and saved at `a.wav`, then edited to 300 frames and unsaved; file B
/// (1000 frames) beside it.
pub(super) fn a_edited_over_b_waiting(scratch: &Scratch) -> (WaveApp, PathBuf, PathBuf) {
    let (a, b) = (scratch.0.join("a.wav"), scratch.0.join("b.wav"));
    write_wav(&a, 100);
    write_wav(&b, 1000);
    let mut app = a_window(scratch);
    let ctx = app.ctx.clone();
    app.open(a.clone(), &ctx);
    settle(&mut app);
    app.editor.as_mut().expect("A is open").insert_silence(0, 200).expect("an edit");
    let state = ask(&mut app, "STATE");
    assert_eq!((field(&state, "frames").as_str(), field(&state, "unsaved").as_str()), ("300", "1"), "{state}");
    (app, a, b)
}
