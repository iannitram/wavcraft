//! Locked tests for #1594:
//! The right dock is clipped at the default 1280 x 720 window.
//!
//! Done when: at 1280 x 720 (and at the 1280 x 800 handheld size) with the default layout,
//! every right-dock tab label and button is fully visible, either because the zone takes the
//! width its content needs or because the tabs scroll or wrap; a test lays out the default
//! workspace at 1280 x 720 and checks that no right-zone tab or button rect is clipped by the
//! panel's left edge.

#[path = "issue1594_tests/dock_bounds.rs"]
mod dock_bounds;
#[path = "issue1594_tests/dock_variants.rs"]
mod dock_variants;

pub(super) use super::*;
use std::path::PathBuf;
pub(super) use wavcraft_core::panels::{DockSide, EDITOR_MIN};

/// Scratch directory guard removed on drop.
pub(super) struct Scratch(pub(super) PathBuf);

impl Scratch {
    /// Creates a fresh scratch directory for the named test.
    pub(super) fn new(name: &str) -> Scratch {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target").join(format!("wavcraft-issue1594-{}-{name}", std::process::id()));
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

/// Builds a headless `WaveApp` using the standard waveform layout.
pub(super) fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app.settings.layout_style = settings::LayoutStyle::Standard;
    app.settings.startup_view = settings::StartupView::Waveform;
    app.mtv.show = false;
    app
}

/// Recursively collects text galley strings and bounding rects from a shape tree.
fn find_text_shapes<'a>(shape: &'a egui::epaint::Shape, out: &mut Vec<(&'a str, Rect)>) {
    match shape {
        egui::epaint::Shape::Text(text) => {
            let r = Rect::from_min_size(text.pos, text.galley.size());
            out.push((text.galley.text(), r));
        }
        egui::epaint::Shape::Vec(shapes) => {
            for s in shapes {
                find_text_shapes(s, out);
            }
        }
        _ => {}
    }
}

/// Named rects: (tab id or text, rect).
pub(super) type Named = Vec<(String, Rect)>;

/// Runs one headless UI frame and returns `(right_zone, right_tabs, text_shapes)`.
pub(super) fn layout_frame(app: &mut WaveApp, width: f32, height: f32) -> (Rect, Named, Named) {
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    <WaveApp as eframe::App>::logic(app, &ctx, &mut frame);
    let mut output = ctx
        .run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))), ..Default::default() }, |ui| {
            <WaveApp as eframe::App>::ui(app, ui, &mut frame)
        });
    output.textures_delta.clear();

    let right_zone = app.zone_rects.iter().find(|(z, _)| *z == DockSide::Right).map(|(_, r)| *r).expect("right dock zone rect must exist");

    let mut text_shapes = Vec::new();
    for shape in &output.shapes {
        find_text_shapes(&shape.shape, &mut text_shapes);
    }
    let shapes = text_shapes.into_iter().map(|(t, r)| (t.to_string(), r)).collect();

    // tab_rects holds every zone's tabs; keep the right zone's own.
    let right_ids = app.layout.visible(DockSide::Right, &app.panels);
    let tabs = app.tab_rects.iter().filter(|(id, _)| right_ids.contains(&id.as_str())).cloned().collect();
    (right_zone, tabs, shapes)
}
