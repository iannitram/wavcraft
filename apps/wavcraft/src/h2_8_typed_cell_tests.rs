//! H2.8 (#1744): drive the real `MarkersUi::panel` Start/End typed cells inside `WaveApp` with
//! egui frames, text input, Enter, Escape, and `ACTION edit.undo`.

#[path = "h2_8_typed_cell_tests/start_cell.rs"]
mod start_cell;

pub(super) use super::*;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Test WAV sample rate in Hz.
pub(super) const RATE: u32 = 48_000;
/// Test WAV length in frames (4 s).
pub(super) const FRAMES: u32 = 4 * RATE;

/// Writes a silent 16-bit mono WAV at `RATE` with `FRAMES` samples.
pub(super) fn write_wav(path: &Path) {
    let data_len = FRAMES * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.resize(44 + data_len as usize, 0);
    std::fs::write(path, out).expect("write test WAV");
}

/// Creates a fresh scratch directory for the named test.
pub(super) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-h2-8-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Builds a headless `WaveApp` backed by a session folder under `dir`.
pub(super) fn window(dir: &Path) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// Pumps headless frames until async open/save operations finish.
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
        assert!(Instant::now() < deadline, "window did not settle");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Sends one control request and settles the window.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    settle(app);
    answer
}

/// Renders one frame of the markers panel inside a central panel.
pub(super) fn run_panel_frame(app: &mut WaveApp, input: egui::RawInput) -> egui::FullOutput {
    let ctx = app.ctx.clone();
    let mut output = ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            app.markers_panel(ui);
        });
    });
    output.textures_delta.clear();
    output
}

/// Finds the screen center of the first text shape matching `needle`.
pub(super) fn find_text_center(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<egui::Pos2> {
    /// Recursively walks `shape` to locate matching text galley text.
    fn walk(shape: &egui::epaint::Shape, needle: &str) -> Option<egui::Pos2> {
        match shape {
            egui::epaint::Shape::Text(t) if t.galley.text() == needle => Some(t.galley.rect.translate(t.pos.to_vec2()).center()),
            egui::epaint::Shape::Vec(v) => v.iter().find_map(|s| walk(s, needle)),
            _ => None,
        }
    }
    shapes.iter().find_map(|c| walk(&c.shape, needle))
}

/// Sends a primary pointer press and release at `pos`.
pub(super) fn click_at(app: &mut WaveApp, pos: egui::Pos2, time: f64) {
    let press = egui::RawInput {
        time: Some(time),
        events: vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        ],
        ..Default::default()
    };
    let _ = run_panel_frame(app, press);
    let release = egui::RawInput {
        time: Some(time + 0.02),
        events: vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ],
        ..Default::default()
    };
    let _ = run_panel_frame(app, release);
}
