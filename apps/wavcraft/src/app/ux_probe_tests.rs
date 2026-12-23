//! Test-only: a window on a tone, whole frames drawn headlessly, and the text they drew.

use egui::{Pos2, Rect, vec2};

use super::*;

/// A folder removed when the test ends.
pub(super) struct Scratch(pub(super) PathBuf);

impl Scratch {
    pub(super) fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-ux-{}-{name}", std::process::id()));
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

pub(super) fn window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// A window with four seconds of tone open.
pub(super) fn with_tone(scratch: &Scratch) -> WaveApp {
    let mut app = window(scratch);
    let ctx = app.ctx.clone();
    assert!(app.control_request("NEWDOC rate=48000 ch=2 bits=32", &ctx).starts_with("OK"));
    assert!(app.control_request("GENERATE tone freq=440 dur=4 amp=-12 wave=sine", &ctx).starts_with("OK"));
    while app.rebuilding.is_some() {
        app.finish_rebuild();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    app.selection = Selection::default();
    app
}

/// Every text run in `shapes`, with the rectangle it takes and its colour.
pub(super) fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect, Color32)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, Rect, Color32)>) {
        match shape {
            egui::Shape::Text(t) => {
                let own = t.galley.job.sections.first().map_or(t.fallback_color, |s| s.format.color);
                let colour = if own == Color32::PLACEHOLDER { t.fallback_color } else { own };
                out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()), t.override_text_color.unwrap_or(colour)));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    shapes.iter().for_each(|s| walk(&s.shape, &mut out));
    out
}

/// The rectangle of the first run of exactly `text`.
pub(super) fn at(drawn: &[(String, Rect, Color32)], text: &str) -> Rect {
    drawn.iter().find(|(t, ..)| t == text).unwrap_or_else(|| panic!("{text:?} is not drawn: {drawn:?}")).1
}

/// One whole frame of the window at `size` with these input events.
pub(super) fn frame(app: &mut WaveApp, size: egui::Vec2, events: Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape> {
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    <WaveApp as eframe::App>::logic(app, &ctx, &mut frame);
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), events, ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| <WaveApp as eframe::App>::ui(app, ui, &mut frame));
    output.textures_delta.clear();
    output.shapes
}

/// Frames until new windows and panels have settled; the last frame's shapes.
pub(super) fn settle(app: &mut WaveApp) -> Vec<egui::epaint::ClippedShape> {
    let size = vec2(1280.0, 800.0);
    for _ in 0..4 {
        frame(app, size, Vec::new());
    }
    frame(app, size, Vec::new())
}
