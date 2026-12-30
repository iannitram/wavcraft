//! Transfer-curve graph plotting, coordinate scale, and unit tests for the Distortion dialog.

use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use wavcraft_core::effects::distortion::{self as dist, CURVE_SMOOTHING, LINEAR, MAX_POINTS, RANGE};

use super::super::curve_edit::{CurveScale, edit_points};
use super::{GRAPH_SIDE, RANGES, SCALE_ROOM, store};
use crate::effect_frame::tick_text;
use crate::theme;

/// Room under a graph for its scale labels.
const SCALE_UNDER: f32 = 15.0;
/// How strongly the other curve shows behind a graph's own.
const GHOST: f32 = 0.35;
/// Radius of a point's handle.
const POINT_R: f32 = 3.5;
/// Grid lines across a graph.
const GRID: usize = 6;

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

/// Draw the interactive transfer curve graph for `side` (0 = Positive, 1 = Negative).
pub(super) fn graph(ui: &mut Ui, v: &mut [f64], side: usize) {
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
    use super::super::{copy_side, side_values};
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
        assert_eq!(super::super::super::curve_edit::nearest(&[(-80.0, -80.0), (0.0, 0.0)], &scale, pos2(209.0, 21.0)), Some(1));
    }
}
