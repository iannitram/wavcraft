//! Painting for the automation lane: zero reference line, curve polyline, and point handles.

use egui::{Pos2, Stroke, pos2};
use wavcraft_core::multitrack::soundcraft_model::AutoParam;

use crate::theme;

use super::LaneCoords;

/// Paint the zero reference line, automation curve, and point handles inside `coords.lane`.
pub(super) fn paint_lane(ui: &egui::Ui, param: &AutoParam, coords: &LaneCoords, pts: &[Pos2]) {
    let lane = coords.lane;
    let p = ui.painter_at(lane);
    let (zero_v, zero_label) = if *param == AutoParam::Volume { (0.0, "0 dB") } else { (0.0, "centre") };
    let zy = coords.to_pos(0.0, zero_v).y;
    p.line_segment([pos2(lane.left(), zy), pos2(lane.right(), zy)], Stroke::new(1.0, theme::pal().hairline));
    p.text(
        pos2(lane.left() + 3.0, zy - 1.0),
        egui::Align2::LEFT_BOTTOM,
        zero_label,
        egui::FontId::monospace(theme::metrics().text_9),
        theme::pal().text_faint,
    );
    let line = theme::pal().marker;
    if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
        let mut path = vec![pos2(lane.left(), first.y)];
        path.extend(pts.iter().copied());
        path.push(pos2(lane.right(), last.y));
        p.add(egui::Shape::line(path, Stroke::new(1.5, line)));
    }
    for q in pts {
        if q.x >= lane.left() - 6.0 && q.x <= lane.right() + 6.0 {
            p.circle_filled(*q, 4.0, line);
            p.circle_stroke(*q, 4.0, Stroke::new(1.0, theme::pal().black));
        }
    }
}
