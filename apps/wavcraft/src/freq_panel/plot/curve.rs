//! Spectrum column aggregation and Lines / Area / Bars curve rendering.

use egui::{Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};
use wavcraft_core::analysis::freq::{FLOOR_DB, Spectrum};

use super::Style;
use super::axis::Axis;

/// The level at each pixel column of the plot: the loudest bin that column covers, or, where a
/// bin covers several columns, the line between its neighbours.
pub(in crate::freq_panel) fn column_levels(row: &[f32], bin_hz: f32, axis: &Axis) -> Vec<f32> {
    let cols = axis.plot.width().floor().max(1.0) as usize;
    (0..cols)
        .map(|c| {
            let (a, b) = (axis.hz_at(axis.plot.left() + c as f32), axis.hz_at(axis.plot.left() + c as f32 + 1.0));
            let (fa, fb) = (a / bin_hz, b / bin_hz);
            let (i0, i1) = (fa.ceil() as usize, (fb.floor() as usize).min(row.len().saturating_sub(1)));
            // Take the peak bin when multiple FFT bins fall inside one pixel column; interpolate otherwise.
            if i0 <= i1 && i0 < row.len() {
                row[i0..=i1].iter().cloned().fold(FLOOR_DB, f32::max)
            } else {
                Spectrum::level_at(row, bin_hz, (a + b) * 0.5)
            }
        })
        .collect()
}

/// Renders a single channel spectrum across the clipped plot rect in Lines, Area, or 3-pixel-wide Bars style.
pub(super) fn draw_curve(painter: &egui::Painter, axis: &Axis, row: &[f32], bin_hz: f32, style: Style, color: Color32) {
    let levels = column_levels(row, bin_hz, axis);
    let x = |c: usize| axis.plot.left() + c as f32 + 0.5;
    let painter = painter.with_clip_rect(axis.plot);
    match style {
        Style::Lines => {
            let pts: Vec<Pos2> = levels.iter().enumerate().map(|(c, &db)| pos2(x(c), axis.y_of(db))).collect();
            painter.add(Shape::line(pts, Stroke::new(1.2, color)));
        }
        Style::Area => {
            let fill = color.gamma_multiply(0.35);
            for (c, &db) in levels.iter().enumerate() {
                painter.line_segment([pos2(x(c), axis.y_of(db)), pos2(x(c), axis.plot.bottom())], Stroke::new(1.0, fill));
            }
            let pts: Vec<Pos2> = levels.iter().enumerate().map(|(c, &db)| pos2(x(c), axis.y_of(db))).collect();
            painter.add(Shape::line(pts, Stroke::new(1.0, color)));
        }
        Style::Bars => {
            let mut c = 0;
            while c < levels.len() {
                let end = (c + 3).min(levels.len());
                let db = levels[c..end].iter().cloned().fold(FLOOR_DB, f32::max);
                let r = Rect::from_min_max(
                    pos2(axis.plot.left() + c as f32, axis.y_of(db)),
                    pos2(axis.plot.left() + end as f32 - 1.0, axis.plot.bottom()),
                );
                painter.rect_filled(r.expand2(vec2(0.0, 0.0)), 0.0, color.gamma_multiply(0.8));
                c += 4;
            }
        }
    }
}
