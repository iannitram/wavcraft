//! Headless frame rendering, pointer input, and word-geometry helpers for L2.4 tests.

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

/// Pointer movement and a primary button press or release at `pos`.
pub(super) fn pointer(pos: Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
    ]
}

/// A full click: a frame with the pointer over `pos` (the window must have drawn the widget under
/// it with the pointer there, as a real mouse does, before the press), then the press in one frame
/// and the release in the next.
pub(super) fn click(app: &mut WaveApp, pos: Pos2) {
    let _ = frame(app, vec![egui::Event::PointerMoved(pos)]);
    let _ = frame(app, pointer(pos, true));
    let _ = frame(app, pointer(pos, false));
}

/// One word as drawn: where it is, and everything that makes it look the way it does.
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

/// Where `word` was drawn inside the right dock, however the panel laid it out: a text run of its
/// own, or a stretch of a longer wrapped run. A whole-word match only (not part of a longer word).
/// The rectangle is the word's glyphs, from the galley's own cursor positions.
pub(super) fn word_drawn(output: &egui::FullOutput, zone: Rect, word: &str) -> Drawn {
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
    assert_eq!(found.len(), 1, "the Transcript panel should draw the word {word:?} once, found {}", found.len());
    found.remove(0)
}

/// Return the bounding rectangle of `word` inside `zone`.
pub(super) fn word_rect(output: &egui::FullOutput, zone: Rect, word: &str) -> Rect {
    word_drawn(output, zone, word).rect
}

/// The right dock's rectangle, as the last frame drew it.
pub(super) fn right_zone(app: &WaveApp) -> Rect {
    app.zone_rects.iter().find(|(zone, _)| *zone == DockSide::Right).map(|(_, rect)| *rect).expect("the right dock is drawn")
}

/// A point in the Transcript panel below every word, so a click there is on empty space.
pub(super) fn empty_point(app: &WaveApp, output: &egui::FullOutput, names: &[&str]) -> Pos2 {
    let zone = right_zone(app);
    let bottom = names.iter().map(|name| word_rect(output, zone, name).bottom()).fold(f32::MIN, f32::max);
    let y = ((bottom + zone.bottom()) * 0.5).clamp(zone.top(), zone.bottom() - 1.0);
    let pos = pos2(zone.center().x, y);
    assert!(names.iter().all(|name| !word_rect(output, zone, name).contains(pos)), "the empty-space point landed on a word");
    pos
}
