//! 9-column HP/L/1-5/H/LP band parameter matrix and bitfield helpers.

mod cells;

use egui::Ui;
use wavcraft_core::effects::peq;

use super::{GRAPH_BANDS, MIN_HZ, band_mask};
use crate::theme;

use cells::{band_toggle, freq_cell, gain_cell, shelf_button, slope_cell};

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
                    let mut width_hz = (freq / values[qi].max(0.05)).clamp(0.01, 480_000.0);
                    let resp =
                        ui.add_enabled(on, egui::DragValue::new(&mut width_hz).speed(5.0).range(0.01..=480_000.0).max_decimals(2).suffix(" Hz"));
                    if resp.changed() {
                        values[qi] = (freq / width_hz.max(0.01)).clamp(0.05, 10_000.0);
                    }
                    if resp.double_clicked() {
                        values[qi] = 2.0;
                    }
                } else {
                    let resp = ui.add_enabled(on, egui::DragValue::new(&mut values[qi]).speed(0.05).range(0.05..=10_000.0).fixed_decimals(2));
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
