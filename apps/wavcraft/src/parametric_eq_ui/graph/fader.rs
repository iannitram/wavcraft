//! Vertical Master Gain fader widget (-80..+40 dB).

use egui::{Align2, FontId, Sense, Stroke, Ui, pos2, vec2};

use super::GAIN_W;
use crate::parametric_eq_ui::GRAPH_H;
use crate::theme;

/// Vertical Gain slider (-80..+40 dB) with calibrated ticks and accent readout.
pub(in crate::parametric_eq_ui) fn draw_gain_fader(ui: &mut Ui, gain_db: &mut f64) {
    let pal = theme::pal();
    ui.vertical(|ui| {
        ui.set_width(GAIN_W);
        ui.horizontal(|ui| {
            ui.add_space(theme::metrics().space_14);
            ui.label(egui::RichText::new("Gain").color(pal.text_dim));
        });
        let (rect, resp) = ui.allocate_exact_size(vec2(GAIN_W, GRAPH_H - theme::metrics().eq_gain_slider_inset), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        let track_x = rect.right() - 16.0;
        let top_y = rect.top() + 10.0;
        let bot_y = rect.bottom() - 10.0;
        let span_y = (bot_y - top_y).max(1.0);
        // Linear map across the 120 dB fader span (+40 dB at top_y down to -80 dB at bot_y).
        let y_of = |db: f64| top_y + ((40.0 - db.clamp(-80.0, 40.0)) / 120.0) as f32 * span_y;

        p.line_segment([pos2(track_x, top_y), pos2(track_x, bot_y)], Stroke::new(2.0, pal.divider));
        for tick in [40, 20, 0, -20, -40, -60, -80] {
            let y = y_of(f64::from(tick));
            p.line_segment([pos2(track_x - 5.0, y), pos2(track_x + 5.0, y)], Stroke::new(1.0, pal.divider));
            p.text(pos2(track_x - 8.0, y), Align2::RIGHT_CENTER, format!("{tick}"), FontId::monospace(theme::metrics().text_9_5), pal.text_dim);
        }
        if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let frac = f64::from(((pos.y - top_y) / span_y).clamp(0.0, 1.0));
            *gain_db = (40.0 - frac * 120.0).clamp(-80.0, 40.0);
        }
        if resp.double_clicked() {
            *gain_db = 0.0;
        }
        let thumb_y = y_of(*gain_db);
        p.circle_filled(pos2(track_x, thumb_y), 6.0, pal.well);
        p.circle_stroke(pos2(track_x, thumb_y), 6.0, Stroke::new(2.0, if resp.hovered() || resp.dragged() { pal.accent } else { pal.text }));

        ui.add_space(theme::metrics().space_xs);
        ui.horizontal(|ui| {
            ui.add_space(theme::metrics().space_s);
            let dv = ui.add(egui::DragValue::new(gain_db).speed(0.2).range(-80.0..=40.0).fixed_decimals(1).suffix(" dB"));
            if dv.double_clicked() {
                *gain_db = 0.0;
            }
        });
    });
}
