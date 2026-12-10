//! Window › Transcript (L2.4): draws the open document's transcript words wrapped in order,
//! highlights the current word, and reports a clicked word's index.

use wavcraft_core::transcript::Word;

/// Draw `words` wrapped in order, highlighting `current` if set. Returns the index of the word
/// clicked this frame, if any.
pub fn show(ui: &mut egui::Ui, words: &[Word], current: Option<usize>) -> Option<usize> {
    if words.is_empty() {
        ui.label("Run Transcribe to see the transcript.");
        return None;
    }
    let m = crate::theme::metrics();
    let pal = crate::theme::pal();
    let font = egui::FontId::proportional(m.text_14);
    let pad = egui::vec2(m.space_3, m.space_xs);
    let mut clicked = None;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(m.space_s, m.space_xs);
        for (index, word) in words.iter().enumerate() {
            let is_current = current == Some(index);
            let text_color = if is_current { ui.visuals().selection.stroke.color } else { pal.text };
            let galley = ui.painter().layout_no_wrap(word.text.clone(), font.clone(), text_color);
            let (rect, response) = ui.allocate_exact_size(galley.size() + pad * 2.0, egui::Sense::click());
            if ui.is_rect_visible(rect) {
                if is_current {
                    ui.painter().rect_filled(rect, m.space_3, ui.visuals().selection.bg_fill);
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, m.space_3, pal.button_off);
                }
                ui.painter().galley(rect.min + pad, galley, text_color);
            }
            if response.clicked() {
                clicked = Some(index);
            }
        }
    });

    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, words: &[Word], current: Option<usize>, events: Vec<egui::Event>) -> (Option<usize>, egui::FullOutput) {
        let mut clicked = None;
        let mut output = ctx.run_ui(
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 240.0))), events, ..Default::default() },
            |ui| {
                clicked = show(ui, words, current);
            },
        );
        output.textures_delta.clear();
        (clicked, output)
    }

    fn pointer(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
        ]
    }

    fn click_at(ctx: &egui::Context, words: &[Word], pos: egui::Pos2) -> Option<usize> {
        let _ = frame(ctx, words, None, vec![egui::Event::PointerMoved(pos)]);
        let _ = frame(ctx, words, None, pointer(pos, true));
        frame(ctx, words, None, pointer(pos, false)).0
    }

    fn find_word_rect(shape: &egui::epaint::Shape, target: &str) -> Option<egui::Rect> {
        match shape {
            egui::epaint::Shape::Text(text) if text.galley.text() == target => Some(text.galley.rect.translate(text.pos.to_vec2())),
            egui::epaint::Shape::Vec(shapes) => shapes.iter().find_map(|s| find_word_rect(s, target)),
            _ => None,
        }
    }

    #[test]
    fn clicking_a_word_returns_its_index() {
        let ctx = egui::Context::default();
        let words = vec![
            Word { text: "Alfa".to_string(), start: 48_000, end: 54_000 },
            Word { text: "Bravo".to_string(), start: 60_000, end: 66_000 },
            Word { text: "Charlie".to_string(), start: 72_000, end: 78_000 },
        ];

        let (_, output) = frame(&ctx, &words, None, vec![]);
        let second = output.shapes.iter().find_map(|clipped| find_word_rect(&clipped.shape, "Bravo")).expect("second word rectangle");

        assert_eq!(click_at(&ctx, &words, second.center()), Some(1));

        let empty = egui::pos2(160.0, 200.0);
        assert_eq!(click_at(&ctx, &words, empty), None);
    }
}
