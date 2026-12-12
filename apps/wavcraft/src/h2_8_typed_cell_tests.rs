//! H2.8 (#1744): drive the real `MarkersUi::panel` Start/End typed cells inside `WaveApp` with
//! egui frames, text input, Enter, Escape, and `ACTION edit.undo`.

use super::*;
use std::path::{Path, PathBuf};
use std::time::Instant;

const RATE: u32 = 48_000;
const FRAMES: u32 = 4 * RATE;

fn write_wav(path: &Path) {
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

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-h2-8-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn window(dir: &Path) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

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
        assert!(Instant::now() < deadline, "window did not settle");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    settle(app);
    answer
}

fn run_panel_frame(app: &mut WaveApp, input: egui::RawInput) -> egui::FullOutput {
    let ctx = app.ctx.clone();
    let mut output = ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            app.markers_panel(ui);
        });
    });
    output.textures_delta.clear();
    output
}

fn find_text_center(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<egui::Pos2> {
    fn walk(shape: &egui::epaint::Shape, needle: &str) -> Option<egui::Pos2> {
        match shape {
            egui::epaint::Shape::Text(t) if t.galley.text() == needle => Some(t.galley.rect.translate(t.pos.to_vec2()).center()),
            egui::epaint::Shape::Vec(v) => v.iter().find_map(|s| walk(s, needle)),
            _ => None,
        }
    }
    shapes.iter().find_map(|c| walk(&c.shape, needle))
}

fn click_at(app: &mut WaveApp, pos: egui::Pos2, time: f64) {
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

#[test]
fn h2_8_typing_start_cell_moves_marker_commits_one_step_and_undoes() {
    let dir = scratch("start-cell");
    let wav = dir.join("four.wav");
    write_wav(&wav);
    let mut app = window(&dir);
    assert_eq!(ask(&mut app, &format!("OPEN {}", wav.display())), "OK");

    // Place a point marker at 0:01.000 (frame 48000).
    assert_eq!(ask(&mut app, "SELECT 48000 48000"), "OK selection=48000-48000");
    assert!(ask(&mut app, "ACTION marker.add").starts_with("OK"));
    let before = ask(&mut app, "MARKERS");
    assert!(before.contains(",48000,48000,"), "expected marker at 48000: {before}");
    let steps_before = app.editor.as_ref().expect("editor").history.steps().len();

    // Frame 1: draw the Markers panel and locate the Start cell ("0:01.000").
    let out = run_panel_frame(&mut app, egui::RawInput { time: Some(1.0), ..Default::default() });
    let start_pos = find_text_center(&out.shapes, "0:01.000").expect("Start cell 0:01.000 should be drawn");

    // First click picks the row; second click (past double-click delay) opens the Start TextEdit.
    click_at(&mut app, start_pos, 1.1);
    click_at(&mut app, start_pos, 2.0);

    // Frame to let the TextEdit take focus, then type "0:02.000" and press Enter.
    let _ = run_panel_frame(&mut app, egui::RawInput { time: Some(2.1), ..Default::default() });
    let _ = run_panel_frame(
        &mut app,
        egui::RawInput {
            time: Some(2.2),
            events: vec![
                egui::Event::Text("0:02.000".to_string()),
                egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE },
            ],
            ..Default::default()
        },
    );

    let after = ask(&mut app, "MARKERS");
    assert!(after.contains(",96000,96000,"), "expected marker moved to 96000: {after}");
    let state = ask(&mut app, "STATE");
    let steps_after = app.editor.as_ref().expect("editor").history.steps().len();
    assert_eq!(steps_after, steps_before + 1, "expected exactly one Move Marker step");
    assert!(state.contains(" undo=Move Marker "), "expected undo=Move Marker in STATE: {state}");

    // Undo restores 48000 (0:01.000).
    assert!(ask(&mut app, "ACTION edit.undo").starts_with("OK"));
    let undone = ask(&mut app, "MARKERS");
    assert!(undone.contains(",48000,48000,"), "expected undo to restore 48000: {undone}");
    let cursor_after_undo = app.editor.as_ref().expect("editor").history.cursor();

    // Opening the Start cell and pressing Escape cancels without moving or adding a step.
    let out = run_panel_frame(&mut app, egui::RawInput { time: Some(3.0), ..Default::default() });
    let start_pos = find_text_center(&out.shapes, "0:01.000").expect("Start cell 0:01.000 after undo");
    click_at(&mut app, start_pos, 4.0);
    let _ = run_panel_frame(&mut app, egui::RawInput { time: Some(4.1), ..Default::default() });
    let _ = run_panel_frame(
        &mut app,
        egui::RawInput {
            time: Some(4.2),
            events: vec![
                egui::Event::Text("0:03.000".to_string()),
                egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE },
            ],
            ..Default::default()
        },
    );
    let after_esc = ask(&mut app, "MARKERS");
    assert!(after_esc.contains(",48000,48000,"), "Escape should cancel without moving: {after_esc}");
    assert_eq!(app.editor.as_ref().expect("editor").history.cursor(), cursor_after_undo);
    assert_eq!(app.editor.as_ref().expect("editor").history.steps().len(), steps_after);

    let _ = std::fs::remove_dir_all(&dir);
}
