//! Frame-drawing probe and Studio-layout assertion helpers for M1.6 tests.

use super::*;

/// What one drawn frame of the window held.
pub(super) struct Drawn {
    pub(super) texts: Vec<(String, egui::Pos2)>,
    pub(super) editor: Option<egui::Rect>,
    pub(super) zones: Vec<(DockSide, egui::Rect)>,
    pub(super) tabs: Vec<String>,
}

impl Drawn {
    pub(super) fn has(&self, text: &str) -> bool {
        self.texts.iter().any(|(t, _)| t == text)
    }

    /// The editor's rectangle; the test fails when the frame drew no editor.
    pub(super) fn editor_rect(&self) -> egui::Rect {
        self.editor.unwrap_or_else(|| panic!("the frame draws no editor; drawn: {:?}", self.texts))
    }

    /// The text drawn over the editor's area.
    pub(super) fn editor_texts(&self) -> Vec<String> {
        let area = self.editor_rect();
        let mut texts: Vec<String> = self.texts.iter().filter(|(_, at)| area.contains(*at)).map(|(t, _)| t.clone()).collect();
        texts.sort();
        texts
    }
}

/// Recursively collect drawn text runs and their center positions.
fn collect_text(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Pos2)>) {
    match shape {
        egui::epaint::Shape::Text(text) => {
            let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
            out.push((text.galley.text().to_string(), rect.center()));
        }
        egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect_text(s, out)),
        _ => {}
    }
}

/// Draw whole frames the way eframe does and read back the last one. A new panel or floating
/// window only settles after a frame or two, so run four.
pub(super) fn draw(app: &mut WaveApp) -> Drawn {
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let mut texts = Vec::new();
    for _ in 0..4 {
        <WaveApp as eframe::App>::logic(app, &ctx, &mut frame);
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| <WaveApp as eframe::App>::ui(app, ui, &mut frame));
        output.textures_delta.clear();
        texts.clear();
        for shape in &output.shapes {
            collect_text(&shape.shape, &mut texts);
        }
    }
    Drawn { texts, editor: app.editor_screen_rect, zones: app.zone_rects.clone(), tabs: app.tab_rects.iter().map(|(id, _)| id.clone()).collect() }
}

/// Whether the Match Loudness panel's body is in the frame.
pub(super) fn draws_match(frame: &Drawn) -> bool {
    frame.has("Match to") && frame.has("Target loudness")
}

/// No dock zone, no tab of a Studio panel, and an editor.
pub(super) fn assert_no_studio_layout(frame: &Drawn, at: &str) {
    assert!(frame.zones.is_empty(), "{at}: Podcast draws no Studio dock zone: {:?}", frame.zones);
    for id in &frame.tabs {
        assert!(!STUDIO_ONLY.contains(&id.as_str()), "{at}: Podcast draws no {id} tab: {:?}", frame.tabs);
    }
    frame.editor_rect();
}
