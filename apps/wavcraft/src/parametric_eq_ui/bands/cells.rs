//! Custom cell widgets for the Parametric EQ 9-column band matrix.

use egui::{Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use wavcraft_core::effects::PEQ_PASS_SLOPES;

use super::super::{MAX_HZ, MIN_HZ};
use crate::theme;

/// Renders a frequency `DragValue` cell with drag speed scaled proportionally to the current Hz value.
pub(super) fn freq_cell(ui: &mut Ui, hz: &mut f64, enabled: bool) {
    let speed = (*hz * 0.015).max(1.0);
    let resp = ui.add_enabled(enabled, egui::DragValue::new(hz).speed(speed).range(MIN_HZ..=MAX_HZ).fixed_decimals(0).suffix(" Hz"));
    let _ = resp;
}

/// Renders a gain `DragValue` cell (-48..+48 dB) that resets to 0.0 dB on double-click.
pub(super) fn gain_cell(ui: &mut Ui, db: &mut f64, enabled: bool) {
    let resp = ui.add_enabled(enabled, egui::DragValue::new(db).speed(0.1).range(-48.0..=48.0).fixed_decimals(1).suffix(" dB"));
    if resp.double_clicked() {
        *db = 0.0;
    }
}

/// Renders a pass-filter slope `ComboBox` mapping discrete `PEQ_PASS_SLOPES` indices into the f64 parameter slot.
pub(super) fn slope_cell(ui: &mut Ui, id: &str, slope: &mut f64, enabled: bool) {
    let cur = slope.round().clamp(0.0, (PEQ_PASS_SLOPES.len() - 1) as f64) as usize;
    ui.add_enabled_ui(enabled, |ui| {
        egui::ComboBox::from_id_salt(id).width(74.0).selected_text(PEQ_PASS_SLOPES.get(cur).copied().unwrap_or("24 dB/Oct")).show_ui(ui, |ui| {
            for (i, label) in PEQ_PASS_SLOPES.iter().enumerate() {
                ui.selectable_value(slope, i as f64, *label);
            }
        });
    });
}

/// Renders a styled band-enable toggle button and returns `true` when clicked.
pub(super) fn band_toggle(ui: &mut Ui, label: &str, on: bool) -> bool {
    let pal = theme::pal();
    let fill = if on { pal.well } else { pal.button_off };
    let lit = theme::ink_on(fill, pal.accent, pal.canvas_text);
    let fg = if on { lit } else { pal.text_dim };
    let stroke = Stroke::new(1.0, if on { lit } else { pal.hairline });
    ui.add_sized([34.0, 22.0], egui::Button::new(egui::RichText::new(label).strong().color(fg)).fill(fill).stroke(stroke))
        .on_hover_text(format!("Toggle {label} band"))
        .clicked()
}

/// Miniature shelf shape toggle button (switches between 12 dB/oct and 6 dB/oct shelf slope).
pub(super) fn shelf_button(ui: &mut Ui, low: bool, gentle: bool, enabled: bool) -> bool {
    let pal = theme::pal();
    let (rect, resp) = ui.allocate_exact_size(
        vec2(theme::metrics().eq_band_switch_width, theme::metrics().eq_band_switch_height),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let p = ui.painter_at(rect);
    let fill = if !enabled {
        pal.track_header_idle
    } else if resp.hovered() {
        pal.track_header_selected
    } else {
        pal.well
    };
    p.rect_filled(rect, 2.0, fill);
    let lit = theme::ink_on(fill, pal.accent, pal.canvas_text);
    p.rect_stroke(rect, 2.0, Stroke::new(1.0, if gentle && enabled { lit } else { pal.divider }), StrokeKind::Inside);
    let col = if !enabled {
        pal.text_faint
    } else if gentle {
        lit
    } else {
        theme::ink_on(fill, pal.text, pal.canvas_text)
    };
    let r = rect.shrink2(vec2(theme::metrics().space_6, theme::metrics().space_5));
    let pts = if low {
        if gentle {
            vec![
                pos2(r.left(), r.top() + 1.0),
                pos2(r.center().x - 3.0, r.top() + 2.0),
                pos2(r.center().x + 4.0, r.bottom() - 1.0),
                pos2(r.right(), r.bottom()),
            ]
        } else {
            vec![pos2(r.left(), r.top()), pos2(r.center().x - 1.0, r.top()), pos2(r.center().x + 2.0, r.bottom()), pos2(r.right(), r.bottom())]
        }
    } else if gentle {
        vec![
            pos2(r.left(), r.bottom()),
            pos2(r.center().x - 4.0, r.bottom() - 1.0),
            pos2(r.center().x + 3.0, r.top() + 2.0),
            pos2(r.right(), r.top() + 1.0),
        ]
    } else {
        vec![pos2(r.left(), r.bottom()), pos2(r.center().x - 2.0, r.bottom()), pos2(r.center().x + 1.0, r.top()), pos2(r.right(), r.top())]
    };
    p.add(Shape::line(pts, Stroke::new(1.5, col)));
    let tip = if gentle { "6 dB/oct gentle shelf (click for 12 dB/oct)" } else { "12 dB/oct shelf (click for 6 dB/oct gentle)" };
    resp.on_hover_text(tip).clicked()
}
