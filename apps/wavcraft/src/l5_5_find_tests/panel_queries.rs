//! Headless frame rendering and shape-inspection helpers for Transcript panel tests.

use super::*;

/// One real window frame: logic, then the window's UI with `events`.
pub(super) fn frame(app: &mut WaveApp, events: Vec<egui::Event>) -> egui::FullOutput {
    let ctx = app.ctx.clone();
    let mut eframe_frame = eframe::Frame::_new_kittest();
    <WaveApp as eframe::App>::logic(app, &ctx, &mut eframe_frame);
    let mut output = ctx.run_ui(
        egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WINDOW.0, WINDOW.1))), events, ..Default::default() },
        |ui| <WaveApp as eframe::App>::ui(app, ui, &mut eframe_frame),
    );
    output.textures_delta.clear();
    output
}

/// One word as drawn: where, and everything that makes it look the way it does.
pub(super) struct Drawn {
    pub(super) rect: Rect,
    pub(super) look: String,
}

/// Every text run and every filled rectangle drawn in `output`.
pub(super) fn shapes_of(output: &egui::FullOutput) -> (Vec<egui::epaint::TextShape>, Vec<(Rect, Color32)>) {
    fn walk(shape: &egui::epaint::Shape, texts: &mut Vec<egui::epaint::TextShape>, fills: &mut Vec<(Rect, Color32)>) {
        match shape {
            egui::epaint::Shape::Text(text) => texts.push(text.clone()),
            egui::epaint::Shape::Rect(rect) => fills.push((rect.rect, rect.fill)),
            egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, texts, fills)),
            _ => {}
        }
    }
    let (mut texts, mut fills) = (Vec::new(), Vec::new());
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut texts, &mut fills);
    }
    (texts, fills)
}

/// Every place `word` was drawn inside `zone`: each whole-word occurrence (a fixture word may
/// occur more than once), as its own text run or inside one wrapped run, with how it looks.
/// (l2_4_panel_tests.rs's `word_drawn`, without its once-only assertion.)
pub(super) fn drawn_as(output: &egui::FullOutput, zone: Rect, word: &str) -> Vec<Drawn> {
    let (texts, fills) = shapes_of(output);
    let mut found: Vec<Drawn> = Vec::new();
    for shape in &texts {
        let galley = &shape.galley;
        let text = galley.text();
        for (byte, _) in text.match_indices(word) {
            let before = text[..byte].chars().next_back();
            let after = text[byte + word.len()..].chars().next();
            if before.is_some_and(char::is_alphanumeric) || after.is_some_and(char::is_alphanumeric) {
                continue;
            }
            let first = text[..byte].chars().count();
            let mut at_start = egui::text::CCursor::new(first);
            at_start.prefer_next_row = true;
            let start = galley.pos_from_cursor(at_start);
            let end = galley.pos_from_cursor(egui::text::CCursor::new(first + word.chars().count()));
            let rect = Rect::from_two_pos(start.min, end.max).translate(shape.pos.to_vec2());
            if !zone.contains_rect(rect) {
                continue;
            }
            // The formatting of the part of the run that holds the word, and the run's colours.
            let section =
                galley.job.sections.iter().find(|s| s.byte_range.start.0 <= byte && byte < s.byte_range.end.0).map(|s| format!("{:?}", s.format));
            // A filled rectangle under the word that is about the size of the word.
            let fill = fills
                .iter()
                .filter(|(r, c)| c.a() > 0 && r.contains(rect.center()) && r.area() <= rect.area() * 4.0)
                .map(|(_, c)| *c)
                .collect::<Vec<_>>();
            let look = format!("{section:?} {:?} {:?} {} fill={fill:?}", shape.override_text_color, shape.fallback_color, shape.opacity_factor);
            found.push(Drawn { rect, look });
        }
    }
    found
}

/// The right dock's rectangle, as the last frame drew it.
pub(super) fn right_zone(app: &WaveApp) -> Rect {
    app.zone_rects.iter().find(|(zone, _)| *zone == DockSide::Right).map(|(_, rect)| *rect).expect("the right dock is drawn")
}
