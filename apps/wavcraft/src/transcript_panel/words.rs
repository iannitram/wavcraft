//! Transcript word flow rendering, click/drag selection, and search match highlighting.

use wavcraft_core::transcript::Word;

/// Draw `words` wrapped in order, highlighting `current` if set. Returns the index of the word
/// clicked this frame, if any.
// Kept for the L2.4 tests: the panel's call site in app.rs uses `show_with_matches`, so nothing in
// a release build calls this wrapper.
#[cfg(test)]
pub(super) fn show(ui: &mut egui::Ui, words: &[Word], current: Option<usize>) -> Option<usize> {
    show_with_drag(ui, words, current).0
}

/// The same drawing as [`show`], and the same click report, plus the first and last word indices
/// dragged over between press and release (`None` when the pointer did not drag). A drag is not a
/// click: the pressed word's response stops the drag on the release frame, and the word under the
/// pointer there is the other end of the range, in either order.
#[cfg(test)]
pub(super) fn show_with_drag(ui: &mut egui::Ui, words: &[Word], current: Option<usize>) -> (Option<usize>, Option<(usize, usize)>) {
    show_with_matches(ui, words, current, &[])
}

/// The same drawing and click report as `show_with_drag`, plus the L5.5 search highlight: each
/// word marked in `matched` (one flag per word, in the words' order, as the window's search gives)
/// is drawn over a filled highlight rectangle, so a search's matches stand out from the words that
/// do not match. An empty `matched` marks nothing, which is what `show_with_drag` passes, so the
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
