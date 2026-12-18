//! 9-column HP/L/1-5/H/LP band parameter matrix and custom cell widgets.

use egui::{Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use wavcraft_core::effects::{PEQ_PASS_SLOPES, peq};

use super::{GRAPH_BANDS, MAX_HZ, MIN_HZ, band_mask};
use crate::theme;

/// Encodes the active-band bitmask (masked to `peq::ALL_BANDS`) back into the flat f64 parameter array.
fn set_band_mask(values: &mut [f64], mask: u32) {
    if let Some(slot) = values.get_mut(peq::BAND_MASK) {
        *slot = f64::from(mask & peq::ALL_BANDS);
    }
}

/// Decodes the low/high shelf slope mode bitfield from the flat f64 parameter array.
fn shelf_flags(values: &[f64]) -> u32 {
    values.get(peq::SHELF_FLAGS).copied().unwrap_or(0.0).round() as u32
}

/// Encodes the 2-bit low/high shelf slope mode bitfield back into the flat f64 parameter array.
fn set_shelf_flags(values: &mut [f64], flags: u32) {
    if let Some(slot) = values.get_mut(peq::SHELF_FLAGS) {
        *slot = f64::from(flags & 3);
    }
}

/// 9-column band control table matching Audition: HP | L | 1 | 2 | 3 | 4 | 5 | H | LP.
pub(super) fn draw_band_table(ui: &mut Ui, values: &mut [f64]) {
    let pal = theme::pal();
    let const_width = values[peq::CONSTANT_WIDTH] >= 0.5;
    let mut mask = band_mask(values);
    let mut sflags = shelf_flags(values);
    let mut hp_on = values[peq::HP_ON] >= 0.5;
    let mut lp_on = values[peq::LP_ON] >= 0.5;

    egui::Grid::new("peq-band-grid").num_columns(10).spacing([6.0, 5.0]).show(ui, |ui| {
        // Row 1: Frequency
        ui.label(egui::RichText::new("Frequency").color(pal.text_dim));
        freq_cell(ui, &mut values[peq::HP_FREQ], hp_on);
        for b in &GRAPH_BANDS {
            freq_cell(ui, &mut values[b.freq_idx], (mask & b.mask_bit) != 0);
        }
        freq_cell(ui, &mut values[peq::LP_FREQ], lp_on);
        ui.end_row();

        // Row 2: Gain / HP-LP Slope
        ui.label(egui::RichText::new("Gain").color(pal.text_dim));
        slope_cell(ui, "peq-hp-slope", &mut values[peq::HP_SLOPE], hp_on);
        for b in &GRAPH_BANDS {
            gain_cell(ui, &mut values[b.gain_idx], (mask & b.mask_bit) != 0);
        }
        slope_cell(ui, "peq-lp-slope", &mut values[peq::LP_SLOPE], lp_on);
        ui.end_row();

        // Row 3: Q / Width & L/H shelf order icon buttons
        ui.label(egui::RichText::new(if const_width { "Width" } else { "Q / Width" }).color(pal.text_dim));
        ui.label(""); // HP column
        if shelf_button(ui, true, (sflags & peq::SHELF_LOW_GENTLE) != 0, (mask & peq::BIT_LOW) != 0) {
            sflags ^= peq::SHELF_LOW_GENTLE;
        }
        for b in &GRAPH_BANDS[1..=5] {
            let on = (mask & b.mask_bit) != 0;
            if let Some(qi) = b.q_idx {
                // Constant-Width mode edits bandwidth in Hz (freq / Q) and converts back to the underlying Q parameter.
                if const_width {
                    let freq = values[b.freq_idx].max(MIN_HZ);
                    let mut width_hz = (freq / values[qi].max(0.1)).clamp(1.0, 20_000.0);
                    let resp =
                        ui.add_enabled(on, egui::DragValue::new(&mut width_hz).speed(5.0).range(1.0..=20_000.0).fixed_decimals(0).suffix(" Hz"));
                    if resp.changed() {
                        values[qi] = (freq / width_hz.max(1.0)).clamp(0.1, 100.0);
                    }
                    if resp.double_clicked() {
                        values[qi] = 2.0;
                    }
                } else {
                    let resp = ui.add_enabled(on, egui::DragValue::new(&mut values[qi]).speed(0.05).range(0.1..=100.0).fixed_decimals(2));
                    if resp.double_clicked() {
                        values[qi] = 2.0;
                    }
                }
            }
        }
        if shelf_button(ui, false, (sflags & peq::SHELF_HIGH_GENTLE) != 0, (mask & peq::BIT_HIGH) != 0) {
            sflags ^= peq::SHELF_HIGH_GENTLE;
        }
        ui.label(""); // LP column
        ui.end_row();

        // Row 4: Band enable toggle buttons
        ui.label(egui::RichText::new("Band").color(pal.text_dim));
        if band_toggle(ui, "HP", hp_on) {
            hp_on = !hp_on;
        }
        for b in &GRAPH_BANDS {
            let on = (mask & b.mask_bit) != 0;
            if band_toggle(ui, b.label, on) {
                mask ^= b.mask_bit;
            }
        }
        if band_toggle(ui, "LP", lp_on) {
            lp_on = !lp_on;
        }
        ui.end_row();
    });

    values[peq::HP_ON] = if hp_on { 1.0 } else { 0.0 };
    values[peq::LP_ON] = if lp_on { 1.0 } else { 0.0 };
    set_band_mask(values, mask);
    set_shelf_flags(values, sflags);
}

/// Renders a frequency `DragValue` cell with drag speed scaled proportionally to the current Hz value.
fn freq_cell(ui: &mut Ui, hz: &mut f64, enabled: bool) {
    let speed = (*hz * 0.015).max(1.0);
    let resp = ui.add_enabled(enabled, egui::DragValue::new(hz).speed(speed).range(MIN_HZ..=MAX_HZ).fixed_decimals(0).suffix(" Hz"));
    let _ = resp;
}

/// Renders a gain `DragValue` cell (-48..+48 dB) that resets to 0.0 dB on double-click.
fn gain_cell(ui: &mut Ui, db: &mut f64, enabled: bool) {
    let resp = ui.add_enabled(enabled, egui::DragValue::new(db).speed(0.1).range(-48.0..=48.0).fixed_decimals(1).suffix(" dB"));
    if resp.double_clicked() {
        *db = 0.0;
    }
}

/// Renders a pass-filter slope `ComboBox` mapping discrete `PEQ_PASS_SLOPES` indices into the f64 parameter slot.
fn slope_cell(ui: &mut Ui, id: &str, slope: &mut f64, enabled: bool) {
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
fn band_toggle(ui: &mut Ui, label: &str, on: bool) -> bool {
    let pal = theme::pal();
    let fg = if on { pal.accent } else { pal.text_dim };
    let fill = if on { pal.well } else { pal.button_off };
    let stroke = Stroke::new(1.0, if on { pal.accent } else { pal.hairline });
    ui.add_sized([34.0, 22.0], egui::Button::new(egui::RichText::new(label).strong().color(fg)).fill(fill).stroke(stroke))
        .on_hover_text(format!("Toggle {label} band"))
        .clicked()
}

/// Miniature shelf shape toggle button (switches between 12 dB/oct and 6 dB/oct shelf slope).
fn shelf_button(ui: &mut Ui, low: bool, gentle: bool, enabled: bool) -> bool {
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
    p.rect_stroke(rect, 2.0, Stroke::new(1.0, if gentle && enabled { pal.accent } else { pal.divider }), StrokeKind::Inside);
    let col = if !enabled {
        pal.text_faint
    } else if gentle {
        pal.accent
    } else {
        pal.text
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
