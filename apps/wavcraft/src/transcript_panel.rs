//! Window › Transcript (L2.4): draws the open document's transcript words wrapped in order,
//! highlights the current word, and reports a clicked word's index. A drag over words (L3.5,
//! #1663) reports the first and last word indices dragged over, so `app.rs` can set the time
//! selection to the words' `range_of` (`TRANSCRIPT select <i> <j>`).

use wavcraft_core::transcript::Word;

/// Draw `words` wrapped in order, highlighting `current` if set. Returns the index of the word
/// clicked this frame, if any.
// Kept for the L2.4 tests: the panel's call site in app.rs uses `show_with_drag`, so nothing in a
// release build calls this wrapper.
#[allow(dead_code)]
pub fn show(ui: &mut egui::Ui, words: &[Word], current: Option<usize>) -> Option<usize> {
    show_with_drag(ui, words, current).0
}

/// The same drawing as [`show`], and the same click report, plus the first and last word indices
/// dragged over between press and release (`None` when the pointer did not drag). A drag is not a
/// click: the pressed word's response stops the drag on the release frame, and the word under the
/// pointer there is the other end of the range, in either order.
pub fn show_with_drag(ui: &mut egui::Ui, words: &[Word], current: Option<usize>) -> (Option<usize>, Option<(usize, usize)>) {
    show_with_matches(ui, words, current, &[])
}

/// The same drawing and click report as [`show_with_drag`], plus the L5.5 search highlight: each
/// word marked in `matched` (one flag per word, in the words' order, as the window's search gives)
/// is drawn over a filled highlight rectangle, so a search's matches stand out from the words that
/// do not match. An empty `matched` marks nothing, which is what [`show_with_drag`] passes, so the
/// drawing is exactly the one it has always been.
pub fn show_with_matches(ui: &mut egui::Ui, words: &[Word], current: Option<usize>, matched: &[bool]) -> (Option<usize>, Option<(usize, usize)>) {
    if words.is_empty() {
        ui.label("Run Transcribe to see the transcript.");
        return (None, None);
    }
    let m = crate::theme::metrics();
    let pal = crate::theme::pal();
    let font = egui::FontId::proportional(m.text_14);
    let pad = egui::vec2(m.space_3, m.space_xs);
    let mut items: Vec<(egui::Rect, egui::Response)> = Vec::with_capacity(words.len());

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(m.space_s, m.space_xs);
        for (index, word) in words.iter().enumerate() {
            let is_current = current == Some(index);
            let is_match = matched.get(index).copied().unwrap_or(false);
            let text_color = if is_current { ui.visuals().selection.stroke.color } else { pal.text };
            let galley = ui.painter().layout_no_wrap(word.text.clone(), font.clone(), text_color);
            let (rect, response) = ui.allocate_exact_size(galley.size() + pad * 2.0, egui::Sense::click_and_drag());
            if ui.is_rect_visible(rect) {
                if is_current {
                    ui.painter().rect_filled(rect, m.space_3, ui.visuals().selection.bg_fill);
                } else if is_match {
                    ui.painter().rect_filled(rect, m.space_3, pal.caution);
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, m.space_3, pal.button_off);
                }
                ui.painter().galley(rect.min + pad, galley, text_color);
            }
            items.push((rect, response));
        }
    });

    let clicked = items.iter().position(|(_, response)| response.clicked());
    let drag = items.iter().position(|(_, response)| response.drag_stopped()).and_then(|first| {
        let pos = items[first].1.interact_pointer_pos()?;
        let last = items.iter().position(|(rect, _)| rect.contains(pos)).unwrap_or(first);
        Some((first.min(last), first.max(last)))
    });

    (clicked, drag)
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

    /// One frame of `show_with_drag` with `events`: the `(clicked, dragged)` it reports.
    ///
    /// `show_with_drag` is the L3.5 extension of `show` the issue names: the same drawing and
    /// the same click report, plus the first and last word indices dragged over between press
    /// and release (`None` when the pointer did not drag). `show` keeps its signature so
    /// `clicking_a_word_returns_its_index` and the `frame` helper above stay as they are; the
    /// panel's call site in app.rs switches to `show_with_drag` and sends the dragged range as
    /// `TRANSCRIPT select {first} {last}`.
    fn drag_frame(ctx: &egui::Context, words: &[Word], events: Vec<egui::Event>) -> (Option<usize>, Option<(usize, usize)>) {
        let mut outcome = (None, None);
        let mut output = ctx.run_ui(
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 240.0))), events, ..Default::default() },
            |ui| {
                outcome = show_with_drag(ui, words, None);
            },
        );
        output.textures_delta.clear();
        outcome
    }

    /// A drag from `from` to `to`: a hover frame, a press frame at `from`, a move frame to `to`
    /// with the button held, and a release frame at `to`.
    fn drag(ctx: &egui::Context, words: &[Word], from: egui::Pos2, to: egui::Pos2) -> (Option<usize>, Option<(usize, usize)>) {
        let _ = drag_frame(ctx, words, vec![egui::Event::PointerMoved(from)]);
        let _ = drag_frame(ctx, words, pointer(from, true));
        let _ = drag_frame(ctx, words, vec![egui::Event::PointerMoved(to)]);
        drag_frame(ctx, words, pointer(to, false))
    }

    #[test]
    fn dragging_across_two_words_returns_both() {
        // The issue's Done-when (L3.5): pressing on word 0, moving to word 1 and releasing
        // reports both dragged word indices, first and last, and no click — the drag is the
        // selection gesture the app turns into `TRANSCRIPT select 0 1`, whose range is the
        // words' `range_of`. A drag is not a click: `clicked` stays `None`.
        //
        // Catches: the drag not reported at all (today `show` sees neither a click nor a drag in
        // this gesture — the release moves too far to be one — and reports nothing), the drag
        // reported as a click on the pressed or the released word alone, and the two indices
        // coming back in the wrong order or swapped.
        let ctx = egui::Context::default();
        let words = vec![
            Word { text: "Alfa".to_string(), start: 48_000, end: 54_000 },
            Word { text: "Bravo".to_string(), start: 60_000, end: 66_000 },
            Word { text: "Charlie".to_string(), start: 72_000, end: 78_000 },
        ];

        let (_, output) = frame(&ctx, &words, None, vec![]);
        let alfa = output.shapes.iter().find_map(|clipped| find_word_rect(&clipped.shape, "Alfa")).expect("first word rectangle");
        let bravo = output.shapes.iter().find_map(|clipped| find_word_rect(&clipped.shape, "Bravo")).expect("second word rectangle");
        let charlie = output.shapes.iter().find_map(|clipped| find_word_rect(&clipped.shape, "Charlie")).expect("third word rectangle");

        assert_eq!(
            drag(&ctx, &words, alfa.center(), bravo.center()),
            (None, Some((0, 1))),
            "a drag from word 0 to word 1 must report both indices and no click"
        );

        // Catches: a constant answer. A second drag over other words reports those words.
        assert_eq!(
            drag(&ctx, &words, bravo.center(), charlie.center()),
            (None, Some((1, 2))),
            "a drag from word 1 to word 2 must report both indices and no click"
        );

        // Catches: every press taken for a drag. A press and release that do not move are a
        // click: `show_with_drag` reports the clicked word, as `show` does, and no drag.
        assert_eq!(drag(&ctx, &words, bravo.center(), bravo.center()), (Some(1), None), "a click on word 1 must report the click and no drag");
    }
}
