//! Moving, adding and removing the points of a drawn curve with the mouse, for the Distortion and
//! FFT Filter graphs.
//!
//! Click an empty place to add a point, drag a point to move it, and drag it off the graph or
//! right-click it to remove it. The two end points only move up and down.

use egui::{PointerButton, Pos2, Rect, Ui};

use crate::theme;

/// How far off a graph a point is dragged before it is removed.
const OFF_GRAPH: f32 = 24.0;

/// A graph and the way its points map to the screen.
pub(super) trait CurveScale {
    fn plot(&self) -> Rect;
    /// Where a point is drawn.
    fn at(&self, point: (f64, f64)) -> Pos2;
    /// The point at a place on the graph (or the nearest place on it).
    fn level(&self, p: Pos2) -> (f64, f64);
}

/// The point of `points` within reach of `p`, the nearest one.
pub(super) fn nearest(points: &[(f64, f64)], scale: &dyn CurveScale, p: Pos2) -> Option<usize> {
    let reach = theme::metrics().handle_grab;
    points
        .iter()
        .enumerate()
        .map(|(k, pt)| (k, scale.at(*pt).distance(p)))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// Apply this frame's clicks and drags to `points` (sorted, two or more). Returns whether they
/// changed.
pub(super) fn edit_points(ui: &Ui, resp: &egui::Response, scale: &dyn CurveScale, points: &mut Vec<(f64, f64)>, max: usize) -> bool {
    let id = resp.id.with("point");
    let Some(pointer) = resp.interact_pointer_pos().or(resp.hover_pos()) else { return false };
    if points.len() < 2 {
        return false;
    }
    let last = points.len() - 1;
    if resp.secondary_clicked() {
        let Some(k) = nearest(points, scale, pointer).filter(|k| *k > 0 && *k < last) else { return false };
        points.remove(k);
        return true;
    }
    let mut changed = false;
    if resp.drag_started_by(PointerButton::Primary) || resp.clicked() {
        let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(pointer);
        let mut held = nearest(points, scale, from);
        if held.is_none() && points.len() < max && scale.plot().contains(from) {
            let new = scale.level(from);
            let k = points.partition_point(|p| p.0 <= new.0).clamp(1, last);
            points.insert(k, new);
            held = Some(k);
            changed = true;
        }
        ui.data_mut(|d| d.insert_temp(id, held));
    }
    if resp.dragged_by(PointerButton::Primary)
        && let Some(k) = ui.data(|d| d.get_temp::<Option<usize>>(id)).flatten().filter(|k| *k < points.len())
    {
        let last = points.len() - 1;
        if k > 0 && k < last && !scale.plot().expand(OFF_GRAPH).contains(pointer) {
            points.remove(k);
            ui.data_mut(|d| d.insert_temp::<Option<usize>>(id, None));
        } else {
            let (x, y) = scale.level(pointer);
            let x = if k == 0 || k == last { points[k].0 } else { x.clamp(points[k - 1].0, points[k + 1].0) };
            points[k] = (x, y);
        }
        changed = true;
    }
    changed
}
