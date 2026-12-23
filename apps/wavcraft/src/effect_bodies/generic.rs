//! Generic Audition-styled effect body and slider tick calculation.

use egui::Ui;
use wavcraft_core::effects::{ParamDesc, ParamKind};

use super::LABEL_W;
use crate::effect_frame::{SLIDER_W, group, row_label, tick_slider, value_field};

/// Labelled ticks for a slider over `min..max`: up to seven at a step of 1, 2 or 5 times a power of ten (decades on a log
/// scale).
pub fn nice_ticks(min: f64, max: f64, log: bool) -> Vec<f64> {
    if max.partial_cmp(&min) != Some(std::cmp::Ordering::Greater) {
        return vec![min];
    }
    if log && min > 0.0 {
        let mut out = Vec::new();
        let mut d = 10f64.powf(min.log10().ceil());
        while d <= max * 1.0001 {
            out.push(d);
            d *= 10.0;
        }
        if out.len() < 2 {
            return vec![min, max];
        }
        return out;
    }
    let raw = (max - min) / 6.0;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(10.0 * mag);
    let mut t = (min / step).ceil() * step;
    let mut out = Vec::new();
    while t <= max + step * 1e-6 {
        out.push(if t.abs() < step * 1e-6 { 0.0 } else { t });
        t += step;
    }
    out
}

/// Every other effect, in Audition's style: one row per setting with a dim right-aligned label,
/// a tick-labelled slider and the blue value (radio buttons or a menu for a choice).
pub(super) fn generic(ui: &mut Ui, descs: &[ParamDesc], values: &mut [f64]) {
    // The label column is as wide as the longest label, or it overflows to the left and drags
    // the whole dialog's content off its edge.
    let font = egui::TextStyle::Body.resolve(ui.style());
    let widest = descs
        .iter()
        .map(|d| ui.painter().layout_no_wrap(format!("{}:", d.label), font.clone(), ui.visuals().text_color()).size().x)
        .fold(0.0_f32, f32::max);
    let column = (LABEL_W + 30.0).max(widest.ceil());
    group(ui, "", |ui| {
        for (d, v) in descs.iter().zip(values.iter_mut()) {
            match d.kind {
                ParamKind::Choice => {
                    ui.horizontal(|ui| {
                        row_label(ui, &format!("{}:", d.label), column);
                        if d.choices.len() <= 3 {
                            for (n, name) in d.choices.iter().enumerate() {
                                if ui.radio(*v as usize == n, *name).clicked() {
                                    *v = n as f64;
                                }
                            }
                        } else {
                            let shown = d.choices.get(*v as usize).copied().unwrap_or("");
                            egui::ComboBox::from_id_salt(d.id).selected_text(shown).show_ui(ui, |ui| {
                                for (n, name) in d.choices.iter().enumerate() {
                                    ui.selectable_value(v, n as f64, *name);
                                }
                            });
                        }
                    });
                }
                _ => {
                    let log = matches!(d.kind, ParamKind::Frequency | ParamKind::Number) && d.min > 0.0 && d.max / d.min >= 100.0;
                    let decimals = if d.max - d.min <= 2.0 {
                        2
                    } else if d.max - d.min <= 50.0 {
                        1
                    } else {
                        0
                    };
                    ui.horizontal(|ui| {
                        row_label(ui, &format!("{}:", d.label), column);
                        tick_slider(ui, v, d.min..=d.max, &nice_ticks(d.min, d.max, log), SLIDER_W, log);
                        value_field(ui, v, d.min..=d.max, d.unit, decimals);
                    });
                }
            }
        }
    });
}
