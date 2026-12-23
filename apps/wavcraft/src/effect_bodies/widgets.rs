//! Shared control and graph widgets used across effect dialog bodies.

use egui::{Align2, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};

use super::GRAPH_H;
use crate::effect_frame::{freq_grid, tick_text, value_field, x_hz};
use crate::theme;

/// A checkbox over a 0/1 setting; returns whether it changed.
pub(super) fn toggle(ui: &mut Ui, v: &mut f64, label: &str) -> bool {
    let mut on = *v >= 0.5;
    let changed = ui.checkbox(&mut on, label).changed();
    if changed {
        *v = if on { 1.0 } else { 0.0 };
    }
    changed
}

/// A menu over a choice setting.
pub(super) fn choice_menu(ui: &mut Ui, id: &str, v: &mut f64, choices: &[&str]) {
    let shown = choices.get(*v as usize).copied().unwrap_or("");
    egui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
        for (n, name) in choices.iter().enumerate() {
            ui.selectable_value(v, n as f64, *name);
        }
    });
}

/// A menu of whole numbers `lo..=hi` over a setting (Audition's Voices and Stages).
pub(super) fn count_menu(ui: &mut Ui, id: &str, v: &mut f64, lo: usize, hi: usize) {
    egui::ComboBox::from_id_salt(id).selected_text(format!("{}", v.round() as usize)).show_ui(ui, |ui| {
        for n in lo..=hi {
            ui.selectable_value(v, n as f64, n.to_string());
        }
    });
}

/// A response graph: the frequency grid, a dB scale from `top` to `bottom` and the curve
/// `db_at(hz)`. Returns early without dividing by zero or looping when the dB span, step, or
/// plot width is degenerate.
pub(super) fn response_graph(ui: &mut Ui, top: f64, bottom: f64, step: f64, db_at: impl Fn(f64) -> f64) -> (Rect, egui::Response) {
    let pal = theme::pal();
    let m = theme::metrics();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(m.about_dialog_height), GRAPH_H), Sense::click_and_drag());
    let plot = Rect::from_min_max(rect.min + vec2(m.space_s, m.space_s), rect.max - vec2(m.nav_height, m.control_height));
    let painter = ui.painter_at(rect);
    painter.rect_filled(plot, 0.0, pal.background);
    if !top.is_finite() || !bottom.is_finite() || (top - bottom).abs() < 1e-9 || step <= 0.0 || !step.is_finite() || plot.width() <= 0.0 {
        return (plot, resp);
    }
    freq_grid(&painter, plot);
    let y_at = |db: f64| plot.top() + plot.height() * ((top - db) / (top - bottom)).clamp(0.0, 1.0) as f32;
    let mut db = top;
    while db >= bottom - 1e-9 {
        let y = y_at(db);
        painter.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, pal.grid));
        painter.text(pos2(plot.right() + 4.0, y), Align2::LEFT_CENTER, tick_text(db), FontId::proportional(m.text_9), pal.text_dim);
        db -= step;
    }
    let points: Vec<_> = (0..=plot.width() as usize)
        .map(|k| {
            let x = plot.left() + k as f32;
            pos2(x, y_at(db_at(x_hz(x, plot))))
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(1.5, pal.ok)));
    (plot, resp)
}

/// A round knob over `range` (drag up or down), its blue value and a dim label under it, as in
/// Audition's Dynamics.
pub(super) fn knob(ui: &mut Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, unit: &str, decimals: usize, log: bool) {
    let pal = theme::pal();
    let m = theme::metrics();
    ui.vertical(|ui| {
        ui.set_width(m.text_field_small_width);
        let (rect, resp) = ui.allocate_exact_size(vec2(m.text_field_small_width, m.nav_height), Sense::drag());
        let (lo, hi) = (*range.start(), *range.end());
        let to_f = |x: f64| if log { (x.max(lo) / lo).ln() / (hi / lo).ln() } else { (x - lo) / (hi - lo) };
        let from_f = |f: f64| if log { lo * (hi / lo).powf(f) } else { lo + f * (hi - lo) };
        if resp.dragged() {
            let f = (to_f(*v) - f64::from(resp.drag_delta().y) / 150.0).clamp(0.0, 1.0);
            let next = from_f(f);
            if next.is_finite() {
                *v = next;
            }
        }
        let c = rect.center();
        let r = 13.0;
        let painter = ui.painter_at(rect);
        painter.circle_stroke(c, r, Stroke::new(1.5, if resp.hovered() { pal.text_strong } else { pal.text }));
        // 270 degrees of travel, from lower left to lower right.
        let a = (135.0 + 270.0 * to_f(*v).clamp(0.0, 1.0)) as f32;
        let dir = vec2(a.to_radians().cos(), a.to_radians().sin());
        painter.line_segment([c + dir * 4.0, c + dir * r], Stroke::new(1.5, pal.text));
        ui.horizontal(|ui| {
            ui.add_space(m.space_6);
            value_field(ui, v, range.clone(), unit, decimals);
        });
        ui.label(egui::RichText::new(label).color(pal.text_dim));
    });
}
