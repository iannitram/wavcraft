//! Custom mixer strip controls: console fader and vertical peak meter.

use soundcraft_model::fader_db_to_pos;

use crate::theme;

use super::FLOOR_DB;

/// Custom tall console fader with recessed track slot, dB tick marks, and track-colored cap outline.
pub(super) fn console_fader_ui(ui: &mut egui::Ui, pos: &mut f32, height: f32, cap_col: egui::Color32) -> (bool, bool) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(theme::metrics().mixer_fader_width, height), egui::Sense::click_and_drag());
    let mut changed = false;
    if (resp.dragged() || resp.clicked())
        && let Some(p) = resp.interact_pointer_pos()
    {
        let usable_top = rect.top() + 12.0;
        let usable_bot = rect.bottom() - 12.0;
        let next = (1.0 - (p.y - usable_top) / (usable_bot - usable_top).max(1.0)).clamp(0.0, 1.0);
        if (next - *pos).abs() > 1e-4 {
            *pos = next;
            changed = true;
        }
    }
    let reset = resp.double_clicked();
    let p = ui.painter();
    let slot_x = rect.center().x + 6.0;
    let slot = egui::Rect::from_min_max(egui::pos2(slot_x - 2.0, rect.top() + 8.0), egui::pos2(slot_x + 2.0, rect.bottom() - 8.0));
    p.rect_filled(slot, 1.0, theme::pal().black);
    // Tick marks along left of fader slot.
    let ticks = [(12.0, "12"), (6.0, "6"), (0.0, "0"), (-6.0, "-6"), (-12.0, "-12"), (-24.0, "-24"), (-48.0, "-48")];
    for (db, lbl) in ticks {
        let f = fader_db_to_pos(db);
        let y = (rect.bottom() - 12.0) - f * (rect.height() - 24.0);
        p.line_segment([egui::pos2(slot.left() - 4.0, y), egui::pos2(slot.left() - 1.0, y)], egui::Stroke::new(1.0, theme::pal().divider));
        p.text(
            egui::pos2(slot.left() - 6.0, y),
            egui::Align2::RIGHT_CENTER,
            lbl,
            egui::FontId::monospace(theme::metrics().text_8_5),
            theme::pal().text_faint,
        );
    }
    // Fader cap: dark body with crisp track-colored outline + center line.
    let cap_y = (rect.bottom() - 12.0) - pos.clamp(0.0, 1.0) * (rect.height() - 24.0);
    let cap = egui::Rect::from_center_size(
        egui::pos2(slot_x, cap_y),
        egui::vec2(theme::metrics().mixer_fader_cap_width, theme::metrics().mixer_fader_cap_height),
    );
    p.rect_filled(cap, 2.0, theme::pal().track_header);
    p.rect_stroke(cap, 2.0, egui::Stroke::new(1.5, cap_col), egui::StrokeKind::Inside);
    p.line_segment(
        [egui::pos2(cap.left() + 3.0, cap.center().y), egui::pos2(cap.right() - 3.0, cap.center().y)],
        egui::Stroke::new(1.0, theme::pal().text),
    );
    (changed, reset)
}

/// A tall vertical peak meter bar from `FLOOR_DB` to +6 dB with dB ticks beside it.
pub(super) fn meter_ui(ui: &mut egui::Ui, peak_db: f32, audible: bool, height: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(theme::metrics().mixer_meter_strip_width, height), egui::Sense::hover());
    let bar = egui::Rect::from_min_max(egui::pos2(rect.left() + 2.0, rect.top() + 8.0), egui::pos2(rect.left() + 14.0, rect.bottom() - 8.0));
    let p = ui.painter();
    p.rect_filled(bar, 1.0, theme::pal().black);
    let top = 6.0;
    let frac = ((peak_db.clamp(FLOOR_DB, top) - FLOOR_DB) / (top - FLOOR_DB)).clamp(0.0, 1.0);
    let h = bar.height() * frac;
    let colour = if peak_db > -3.0 {
        theme::pal().alert
    } else if peak_db > -12.0 {
        theme::pal().caution
    } else if audible {
        theme::pal().ok
    } else {
        theme::pal().divider
    };
    let fill = egui::Rect::from_min_max(egui::pos2(bar.left() + 1.0, bar.bottom() - h), egui::pos2(bar.right() - 1.0, bar.bottom()));
    p.rect_filled(fill, 0.0, colour);
    for db in [0.0, -6.0, -12.0, -18.0, -24.0, -36.0, -48.0] {
        let f = ((db - FLOOR_DB) / (top - FLOOR_DB)).clamp(0.0, 1.0);
        let y = bar.bottom() - f * bar.height();
        p.line_segment([egui::pos2(bar.right() + 1.0, y), egui::pos2(bar.right() + 4.0, y)], egui::Stroke::new(1.0, theme::pal().divider));
        p.text(
            egui::pos2(bar.right() + 6.0, y),
            egui::Align2::LEFT_CENTER,
            format!("{db:.0}"),
            egui::FontId::monospace(theme::metrics().text_8_5),
            theme::pal().text_faint,
        );
    }
}
