//! Compact time slot labels, channel chip labels, lane rects, and transcript lane.

use crate::app::*;

/// A Zoom to Time slot's span for a menu or tooltip: "250 ms", "5 s", "2 min".
pub(in crate::app) fn slot_text(secs: f64) -> String {
    if secs < 1.0 {
        format!("{} ms", (secs * 1000.0).round())
    } else if secs < 60.0 {
        format!("{} s", (secs * 100.0).round() / 100.0)
    } else {
        format!("{} min", (secs / 60.0 * 100.0).round() / 100.0)
    }
}

/// A document name takes precedence over the mask's speaker label or channel number.
pub(in crate::app) fn chip_label(user_or_ixml: Option<&str>, mask_label: &str) -> String {
    user_or_ixml.filter(|name| !name.is_empty()).unwrap_or(mask_label).to_string()
}

/// The vertical slice of `area` for channel `ch` of `channels`.
pub(in crate::app) fn lane(area: Rect, ch: usize, channels: usize) -> Rect {
    let h = area.height() / channels.max(1) as f32;
    Rect::from_min_max(pos2(area.left(), area.top() + h * ch as f32), pos2(area.right(), area.top() + h * (ch + 1) as f32))
}

/// The transcript lane under the waveform (L2.6): one box per word in the view with the word's
/// text inside, and the index of the box a click landed on.
pub(in crate::app) fn draw_transcript_lane(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    strip: Rect,
    view: &Viewport,
    words: &[wavcraft_core::transcript::Word],
    width_px: u32,
) -> Option<usize> {
    painter.rect_filled(strip, 0.0, theme::pal().well);
    painter.line_segment(
        [pos2(strip.left(), strip.top()), pos2(strip.right(), strip.top())],
        Stroke::new(theme::metrics().line_width, theme::pal().divider),
    );
    let view_start = view.start.max(0.0).round() as u64;
    let view_end = view.end(strip.width().max(1.0)).max(0.0).round() as u64;
    let mut clicked = None;
    for (x0, x1, index) in wavcraft_core::transcript::lane_boxes(words, view_start, view_end, width_px) {
        let box_rect = Rect::from_min_max(
            pos2(strip.left() + x0 as f32, strip.top() + theme::metrics().line_width),
            pos2(strip.left() + x1.max(x0 + 1) as f32, strip.bottom()),
        );
        let resp = ui.interact(box_rect, ui.id().with(("transcript-box", index)), Sense::click());
        painter.rect_filled(box_rect, 2.0, if resp.hovered() { theme::pal().accent_fill } else { theme::pal().well });
        painter.rect_stroke(box_rect, 2.0, Stroke::new(theme::metrics().line_width, theme::pal().divider), egui::StrokeKind::Inside);
        if let Some(w) = words.get(index) {
            painter.text(
                pos2(box_rect.left() + theme::metrics().space_xs, box_rect.center().y),
                egui::Align2::LEFT_CENTER,
                &w.text,
                egui::FontId::proportional(theme::metrics().text_12),
                theme::pal().text_dim,
            );
        }
        if resp.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}
