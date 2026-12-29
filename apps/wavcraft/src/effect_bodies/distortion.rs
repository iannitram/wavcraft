//! The Distortion dialog body: the Positive and the Negative curve side by side, each with its
//! Curve Smoothing, the buttons between them that link the two or copy one onto the other, then
//! Time Smoothing, dB Range and Linear Scale.
//!
//! Each graph shows the other curve faintly behind its own. The points are edited with
//! [`curve_edit`](super::curve_edit).

use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use wavcraft_core::effects::distortion::{self as dist, COUNT, CURVE_SMOOTHING, LINEAR, MAX_POINTS, MIN_POINTS, POINTS, RANGE, TIME_SMOOTHING};

use super::BodyState;
use super::curve_edit::{CurveScale, edit_points};
use super::widgets::toggle;
use crate::effect_frame::{group, tick_text, value_field};
use crate::theme;

/// Side of each graph.
const GRAPH_SIDE: f32 = 230.0;
/// Room right of a graph for its scale, and under it.
const SCALE_ROOM: f32 = 30.0;
const SCALE_UNDER: f32 = 15.0;
/// How far down the buttons between the graphs start.
const BUTTONS_DOWN: f32 = 76.0;
/// Width of the column of buttons between the graphs.
const BETWEEN_W: f32 = 34.0;
/// How strongly the other curve shows behind a graph's own.
const GHOST: f32 = 0.35;
/// Radius of a point's handle.
const POINT_R: f32 = 3.5;
/// Grid lines across a graph.
const GRID: usize = 6;
/// The narrowest and widest dB Range.
const RANGES: std::ops::RangeInclusive<f64> = -120.0..=-10.0;

pub(super) fn distortion(ui: &mut Ui, v: &mut [f64], state: &mut BodyState) {
    let before = [side_values(v, 0), side_values(v, 1)];
    ui.horizontal_top(|ui| {
        curve_column(ui, v, 0, "Positive");
        ui.allocate_ui(vec2(BETWEEN_W, GRAPH_SIDE), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(BUTTONS_DOWN);
                ui.toggle_value(&mut state.distortion_linked, "\u{1f517}").on_hover_text("Link the two graphs");
                if ui.button("\u{25b6}").on_hover_text("Copy Positive to Negative").clicked() {
                    copy_side(v, 0);
                }
                if ui.button("\u{25c0}").on_hover_text("Copy Negative to Positive").clicked() {
                    copy_side(v, 1);
                }
            });
        });
        curve_column(ui, v, 1, "Negative");
    });
    if state.distortion_linked {
        // The side just changed leads.
        if side_values(v, 1) != before[1] && side_values(v, 0) == before[0] {
            copy_side(v, 1);
        } else if side_values(v, 0) != before[0] {
            copy_side(v, 0);
        }
    }
    ui.add_space(theme::metrics().space_6);
    group(ui, "Settings", |ui| {
        ui.horizontal(|ui| {
            let label = |ui: &mut Ui, text: &str| ui.label(egui::RichText::new(text).color(theme::pal().text_dim));
            label(ui, "Time Smoothing:");
            value_field(ui, &mut v[TIME_SMOOTHING], 0.0..=100.0, "%", 0);
            label(ui, "dB Range:");
            value_field(ui, &mut v[RANGE], RANGES, "dB", 0);
            toggle(ui, &mut v[LINEAR], "Linear Scale");
        });
    });
}

/// Everything that belongs to one curve: its smoothing, point count and points.
fn side_values(v: &[f64], side: usize) -> [f64; 2 + 2 * MAX_POINTS] {
    let mut out = [0.0; 2 + 2 * MAX_POINTS];
    out[0] = v[CURVE_SMOOTHING[side]];
    out[1] = v[COUNT[side]];
    out[2..].copy_from_slice(&v[POINTS[side]..POINTS[side] + 2 * MAX_POINTS]);
    out
}

/// Copy curve `from` over the other one.
fn copy_side(v: &mut [f64], from: usize) {
    let to = 1 - from;
    v[CURVE_SMOOTHING[to]] = v[CURVE_SMOOTHING[from]];
    v[COUNT[to]] = v[COUNT[from]];
    v.copy_within(POINTS[from]..POINTS[from] + 2 * MAX_POINTS, POINTS[to]);
}

/// Write `points` as curve `side`.
fn store(v: &mut [f64], side: usize, points: &[(f64, f64)]) {
    let n = points.len().clamp(MIN_POINTS, MAX_POINTS);
    v[COUNT[side]] = n as f64;
    for (k, (input, output)) in points.iter().take(n).enumerate() {
        v[POINTS[side] + 2 * k] = *input;
        v[POINTS[side] + 2 * k + 1] = *output;
    }
}

fn curve_column(ui: &mut Ui, v: &mut [f64], side: usize, title: &str) {
    ui.push_id(title, |ui| {
        ui.vertical(|ui| {
            ui.set_width(GRAPH_SIDE + SCALE_ROOM);
            ui.label(egui::RichText::new(title).color(theme::pal().text_dim));
            graph(ui, v, side);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Curve Smoothing:").color(theme::pal().text_dim));
                value_field(ui, &mut v[CURVE_SMOOTHING[side]], 0.0..=100.0, "%", 0);
            });
        });
    });
}

/// Where the graph puts levels, `floor` dB at the left and bottom edge.
struct Scale {
    plot: Rect,
    floor: f64,
}

impl CurveScale for Scale {
    fn plot(&self) -> Rect {
        self.plot
    }
    fn at(&self, (input, output): (f64, f64)) -> Pos2 {
        let part = |db: f64| (1.0 - db / self.floor).clamp(0.0, 1.0) as f32;
        pos2(self.plot.left() + self.plot.width() * part(input), self.plot.bottom() - self.plot.height() * part(output))
    }
    fn level(&self, p: Pos2) -> (f64, f64) {
        let part = |f: f32| self.floor * (1.0 - f64::from(f.clamp(0.0, 1.0)));
        (part((p.x - self.plot.left()) / self.plot.width()), part((self.plot.bottom() - p.y) / self.plot.height()))
    }
}

fn graph(ui: &mut Ui, v: &mut [f64], side: usize) {
    let pal = theme::pal();
    let m = theme::metrics();
    let (rect, resp) = ui.allocate_exact_size(vec2(GRAPH_SIDE + SCALE_ROOM, GRAPH_SIDE + SCALE_UNDER), Sense::click_and_drag());
    let scale = Scale {
        plot: Rect::from_min_size(rect.min + vec2(0.0, m.space_6), vec2(GRAPH_SIDE, GRAPH_SIDE)),
        floor: v[RANGE].clamp(*RANGES.start(), *RANGES.end()),
    };
    let mut points = dist::points(v, side);
    if edit_points(ui, &resp, &scale, &mut points, MAX_POINTS) {
        store(v, side, &points);
    }

    let painter = ui.painter_at(rect);
    painter.rect_filled(scale.plot, 0.0, pal.black);
    let linear = v[LINEAR] >= 0.5;
    for k in 0..=GRID {
        let db = scale.floor * k as f64 / GRID as f64;
        painter.line_segment([scale.at((db, 0.0)), scale.at((db, scale.floor))], Stroke::new(1.0, pal.grid));
        painter.line_segment([scale.at((scale.floor, db)), scale.at((0.0, db))], Stroke::new(1.0, pal.grid));
        let word = if linear { format!("{:.1}", 1.0 - k as f64 / GRID as f64) } else { tick_text(db.round()) };
        painter.text(scale.at((0.0, db)) + vec2(m.space_s, 0.0), Align2::LEFT_CENTER, word, FontId::proportional(m.text_9), pal.text_dim);
    }
    // Green for Positive and red for Negative, as in Audition.
    let color = |side: usize| if side == 0 { pal.ok } else { pal.alert };
    let line = |side: usize, points: &[(f64, f64)]| -> Vec<Pos2> {
        dist::shape(points, v[CURVE_SMOOTHING[side]] / 100.0).into_iter().map(|p| scale.at(p)).collect()
    };
    let other = 1 - side;
    painter.add(egui::Shape::line(line(other, &dist::points(v, other)), Stroke::new(1.0, color(other).gamma_multiply(GHOST))));
    painter.add(egui::Shape::line(line(side, &points), Stroke::new(1.5, color(side))));
    for p in &points {
        let center = scale.at(*p);
        painter.circle_filled(center, POINT_R, pal.white);
        painter.circle_stroke(center, POINT_R, Stroke::new(m.line_width, pal.black));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> Vec<f64> {
        wavcraft_core::effects::find("distortion").expect("registered").parameters().iter().map(|d| d.default).collect()
    }

    #[test]
    fn copying_a_side_makes_the_curves_equal() {
        let mut v = defaults();
        store(&mut v, 0, &[(-60.0, -50.0), (-30.0, -10.0), (0.0, -3.0)]);
        v[CURVE_SMOOTHING[0]] = 40.0;
        copy_side(&mut v, 0);
        assert_eq!(side_values(&v, 0), side_values(&v, 1));
        assert_eq!(dist::points(&v, 1), vec![(-60.0, -50.0), (-30.0, -10.0), (0.0, -3.0)]);
    }

    #[test]
    fn the_graph_maps_levels_there_and_back() {
        let scale = Scale { plot: Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 200.0)), floor: -80.0 };
        assert_eq!(scale.at((-80.0, -80.0)), pos2(10.0, 220.0));
        assert_eq!(scale.at((0.0, 0.0)), pos2(210.0, 20.0));
        let (i, o) = scale.level(scale.at((-20.0, -60.0)));
        assert!((i + 20.0).abs() < 1e-3 && (o + 60.0).abs() < 1e-3);
        assert_eq!(super::super::curve_edit::nearest(&[(-80.0, -80.0), (0.0, 0.0)], &scale, pos2(209.0, 21.0)), Some(1));
    }
}
