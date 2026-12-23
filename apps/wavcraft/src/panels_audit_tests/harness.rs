//! Draws one part of the window at a given size, and reads and clicks the text it drew.

use super::*;

/// A text run that was drawn: its text, rectangle and the rectangle it was clipped to.
pub(super) struct Run {
    pub(super) text: String,
    pub(super) rect: egui::Rect,
    pub(super) clip: egui::Rect,
}

/// A scratch folder for one test.
pub(super) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-panels-audit-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// A window that reads and writes no settings, recent files, presets or workspaces outside `dir`.
pub(super) fn window(dir: &Path) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app.workspaces = Workspaces::new(Some(dir.join("workspaces")), "Default");
    app.rack.set_preset_store(Some(wavcraft_core::presets::Presets::at(dir.join("presets"))));
    app
}

/// Open a second of quiet 48 kHz mono as `name` in `dir`.
pub(super) fn open_file(app: &mut WaveApp, dir: &Path, name: &str) {
    let frames = 48_000u32;
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(36 + frames * 2).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&[16, 0, 0, 0, 1, 0, 1, 0]);
    out.extend_from_slice(&48_000u32.to_le_bytes());
    out.extend_from_slice(&96_000u32.to_le_bytes());
    out.extend_from_slice(&[2, 0, 16, 0]);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(frames * 2).to_le_bytes());
    out.resize(out.len() + frames as usize * 2, 0);
    let path = dir.join(name);
    std::fs::write(&path, out).expect("write the test WAV");
    let ctx = app.ctx.clone();
    assert_eq!(app.control_request(&format!("OPEN {}", path.display()), &ctx), "OK");
    let deadline = Instant::now() + std::time::Duration::from_secs(60);
    while app.editor.is_none() || app.opening.is_some() || app.rebuilding.is_some() {
        frame(app, (800.0, 600.0), vec![], &mut |app, ui| {
            app.finish_opening();
            app.pump_open_queue(ui.ctx());
            app.finish_rebuild();
        });
        assert!(Instant::now() < deadline, "the file did not open");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// One frame of `body` in a window of `size` points: the text runs drawn.
pub(super) fn frame(app: &mut WaveApp, size: (f32, f32), events: Vec<egui::Event>, body: &mut dyn FnMut(&mut WaveApp, &mut egui::Ui)) -> Vec<Run> {
    fn walk(shape: &egui::epaint::Shape, clip: egui::Rect, out: &mut Vec<Run>) {
        match shape {
            egui::epaint::Shape::Text(t) => {
                out.push(Run { text: t.galley.text().to_string(), rect: t.galley.rect.translate(t.pos.to_vec2()), clip });
            }
            egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, clip, out)),
            _ => {}
        }
    }
    let ctx = app.ctx.clone();
    let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0, size.1)));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| body(app, ui));
    output.textures_delta.clear();
    let mut runs = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, clipped.clip_rect, &mut runs);
    }
    runs
}

/// A few frames of `body`, so that sizes measured in one frame are used in the next.
pub(super) fn draw(app: &mut WaveApp, size: (f32, f32), body: &mut dyn FnMut(&mut WaveApp, &mut egui::Ui)) -> Vec<Run> {
    for _ in 0..30 {
        frame(app, size, vec![], body);
    }
    frame(app, size, vec![], body)
}

/// Whether a run reading exactly `text` is drawn whole inside a window of `size`.
pub(super) fn whole(runs: &[Run], size: (f32, f32), text: &str) -> bool {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0, size.1));
    runs.iter().any(|r| r.text == text && screen.contains_rect(r.rect) && r.clip.contains(r.rect.center()) && r.rect.right() <= r.clip.right() + 1.0)
}

/// The centre of the first run reading exactly `text`.
pub(super) fn at(runs: &[Run], text: &str) -> egui::Pos2 {
    let all: Vec<&str> = runs.iter().map(|r| r.text.as_str()).collect();
    runs.iter().find(|r| r.text == text).unwrap_or_else(|| panic!("no {text:?} among {all:?}")).rect.center()
}

/// A click at `pos`: a hover frame, a press frame and a release frame.
pub(super) fn click(app: &mut WaveApp, size: (f32, f32), pos: egui::Pos2, body: &mut dyn FnMut(&mut WaveApp, &mut egui::Ui)) {
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(app, size, vec![egui::Event::PointerMoved(pos)], body);
    frame(app, size, vec![button(true)], body);
    frame(app, size, vec![button(false)], body);
}

/// The body of panel `id`, as a docked zone draws it.
pub(super) fn panel(id: &'static str) -> impl FnMut(&mut WaveApp, &mut egui::Ui) {
    move |app, ui| app.panel_body(id, ui)
}
