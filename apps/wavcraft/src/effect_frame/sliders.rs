//! Shared slider controls and tick formatting for effect dialogs.

use std::ops::RangeInclusive;

use egui::{Align2, FontId, Sense, Stroke, Ui, pos2, vec2};

use super::SLIDER_W;
use super::widgets::{row_label, value_field};
use crate::theme;

/// Height of a horizontal slider with its tick labels.
const SLIDER_H: f32 = 28.0;
/// Radius of a slider's round knob.
const KNOB_R: f32 = 5.0;

/// Where `v` sits along `range` (0 to 1), on a log scale when `log`.
pub(super) fn frac(v: f64, range: &RangeInclusive<f64>, log: bool) -> f32 {
    let (a, b) = (*range.start(), *range.end());
    let f = if log && a > 0.0 { (v.max(a).ln() - a.ln()) / (b.ln() - a.ln()) } else { (v - a) / (b - a) };
    f.clamp(0.0, 1.0) as f32
}

/// The value at `f` (0 to 1) along `range`.
pub(super) fn unfrac(f: f32, range: &RangeInclusive<f64>, log: bool) -> f64 {
    let (a, b) = (*range.start(), *range.end());
    let f = f64::from(f.clamp(0.0, 1.0));
    if log && a > 0.0 { (a.ln() + f * (b.ln() - a.ln())).exp() } else { a + f * (b - a) }
}

/// Short tick text: 1000 as "1k", -20 as "-20", 0.5 as "0.5".
pub fn tick_text(v: f64) -> String {
    if v.abs() >= 1000.0 && (v / 1000.0).fract() == 0.0 {
        format!("{}k", v / 1000.0)
    } else if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

/// Audition's horizontal slider: tick labels above a hairline track with small ticks, and a
/// round knob. `labels` are the labelled ticks; four small ticks fall between each pair.
pub fn tick_slider(ui: &mut Ui, value: &mut f64, range: RangeInclusive<f64>, labels: &[f64], width: f32, log: bool) -> egui::Response {
    let pal = theme::pal();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, SLIDER_H), Sense::click_and_drag());
    let track_y = rect.bottom() - KNOB_R - 2.0;
    let x0 = rect.left() + KNOB_R;
    let x1 = rect.right() - KNOB_R;
    let x_at = |v: f64| x0 + (x1 - x0) * frac(v, &range, log);
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked())
    {
        let v = unfrac((p.x - x0) / (x1 - x0).max(1.0), &range, log);
        if v != *value {
            *value = v;
            resp.mark_changed();
        }
    }
    // Wide enough for an end label such as "-100" to show whole.
    let m = theme::metrics();
    let painter = ui.painter_at(rect.expand2(vec2(m.space_14, m.space_xs)));
    let font = FontId::proportional(m.text_9);
    painter.line_segment([pos2(x0, track_y), pos2(x1, track_y)], Stroke::new(1.0, pal.text_faint));
    for w in labels.windows(2) {
        for k in 1..5 {
            let v = w[0] + (w[1] - w[0]) * f64::from(k) / 5.0;
            let x = x_at(v);
            painter.line_segment([pos2(x, track_y - 2.0), pos2(x, track_y)], Stroke::new(1.0, pal.text_faint));
        }
    }
    for &l in labels {
        let x = x_at(l);
        painter.line_segment([pos2(x, track_y - 4.0), pos2(x, track_y)], Stroke::new(1.0, pal.text_dim));
        painter.text(pos2(x, track_y - 5.0), Align2::CENTER_BOTTOM, tick_text(l), font.clone(), pal.text_dim);
    }
    let k = pos2(x_at(*value), track_y);
    let knob_fill = if resp.hovered() || resp.dragged() { pal.text_strong } else { pal.background };
    painter.circle(k, KNOB_R, knob_fill, Stroke::new(1.5, pal.text));
    resp
}

/// A slider row: dim label, tick slider and the blue value with its unit.
#[allow(clippy::too_many_arguments)]
pub fn slider_row(
    ui: &mut Ui,
    label: &str,
    label_w: f32,
    value: &mut f64,
    range: RangeInclusive<f64>,
    labels: &[f64],
    unit: &str,
    decimals: usize,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        row_label(ui, label, label_w);
        changed |= tick_slider(ui, value, range.clone(), labels, SLIDER_W, false).changed();
        changed |= value_field(ui, value, range, unit, decimals).changed();
    });
    changed
}

/// A vertical band slider, as in Audition's Graphic Equalizer: a scale of `±span` with labelled
/// ticks every `step`, and a round knob. Returns whether it changed.
pub fn band_slider(ui: &mut Ui, value: &mut f64, span: f64, step: f64, height: f32, width: f32, labels: bool) -> bool {
    let pal = theme::pal();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let (y0, y1) = (rect.top() + KNOB_R + 2.0, rect.bottom() - KNOB_R - 2.0);
    let cx = rect.center().x;
    let y_at = |v: f64| y1 - (y1 - y0) * (((v + span) / (2.0 * span)).clamp(0.0, 1.0) as f32);
    let mut changed = false;
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked())
    {
        let v = ((f64::from((y1 - p.y) / (y1 - y0).max(1.0))) * 2.0 * span - span).clamp(-span, span);
        let v = (v * 10.0).round() / 10.0;
        if v != *value {
            *value = v;
            changed = true;
        }
    }
    if resp.double_clicked() {
        *value = 0.0;
        changed = true;
    }
    let painter = ui.painter_at(rect.expand(2.0));
    let font = FontId::proportional(theme::metrics().text_9);
    // A tick every half step; every other one (each whole step) is longer and labelled.
    let halves = ((2.0 * span / step).round() as i64).max(1);
    for k in -halves..=halves {
        let t = k as f64 * step / 2.0;
        let y = y_at(t);
        let whole = k % 2 == 0;
        let half = if whole { 5.0 } else { 3.0 };
        painter.line_segment([pos2(cx - half, y), pos2(cx + half, y)], Stroke::new(1.0, pal.text_faint));
        if labels && whole {
            painter.text(pos2(rect.left(), y), Align2::LEFT_CENTER, tick_text(t), font.clone(), pal.text_dim);
        }
    }
    painter.line_segment([pos2(cx, y0), pos2(cx, y1)], Stroke::new(1.0, pal.text_faint));
    let k = pos2(cx, y_at(*value));
    painter.circle(k, KNOB_R + 1.0, if resp.hovered() || resp.dragged() { pal.text_strong } else { pal.background }, Stroke::new(1.5, pal.text));
    changed
}
