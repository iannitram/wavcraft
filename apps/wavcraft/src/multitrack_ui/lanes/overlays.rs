//! Timeline lane overlays (time selection, playhead, snap guide, razor preview, drag ghosts, and drop highlight).

use egui::{Rect, Stroke, StrokeKind, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::TrackId;

use crate::theme;

use super::super::ruler::{collect_snap_targets, snap_sample};
use super::super::state::{FrameMetrics, MtTool, MtView};
use super::row::{RowDrawCtx, TrackRowGeom};

/// Precompute the hovered razor cut sample when the Razor tool is active over the timeline lanes.
pub(super) fn compute_razor_hover_sample(ui: &egui::Ui, mt: &Multitrack, tool: MtTool, ruler_lane: Rect, fm: &FrameMetrics) -> Option<i64> {
    if tool != MtTool::Razor {
        return None;
    }
    ui.input(|i| i.pointer.hover_pos()).filter(|p| p.x >= ruler_lane.left() && p.x <= ruler_lane.right()).map(|p| {
        let raw = (f64::from((p.x - ruler_lane.left() + fm.scroll_x).max(0.0)) / f64::from(fm.pps) * fm.rate_hz).round() as i64;
        if fm.snap_enabled {
            let targets = collect_snap_targets(mt, &[], fm.ph_samples);
            snap_sample(raw, &targets, fm.pps, fm.rate_hz).0
        } else {
            raw
        }
    })
}

impl MtView {
    /// Paint time-selection veil, playhead, snap guide, razor preview, right-drag ghost, and drop highlight.
    pub(super) fn paint_lane_overlays(&self, p: &egui::Painter, mt: &Multitrack, id: TrackId, geom: TrackRowGeom, ctx: &RowDrawCtx<'_>) {
        let TrackRowGeom { row, lane, row_h } = geom;
        // The time selection: a light veil over the lane and its clips, as in Audition.
        if let Some((a, b)) = mt.selection_seconds() {
            let sr = Rect::from_min_max(
                pos2(lane.left() + a as f32 * ctx.fm.pps - ctx.fm.scroll_x, lane.top()),
                pos2(lane.left() + b as f32 * ctx.fm.pps - ctx.fm.scroll_x, lane.bottom()),
            );
            p.rect_filled(sr, 0.0, theme::selection_veil());
            p.rect_stroke(sr, 0.0, Stroke::new(1.0, theme::selection_edge()), StrokeKind::Inside);
        }
        // Playhead vertical red line across every track lane.
        p.line_segment([pos2(ctx.ph_x, lane.top()), pos2(ctx.ph_x, lane.bottom())], Stroke::new(1.5, theme::pal().alert));
        // Active snap guide line.
        if let Some(sg) = self.snap_guide {
            let sg_x = ctx.sample_x(sg);
            p.line_segment([pos2(sg_x, lane.top()), pos2(sg_x, lane.bottom())], Stroke::new(1.5, theme::pal().accent));
        }
        // Razor vertical cut cursor preview.
        if let Some(rs) = ctx.razor_hover_sample {
            let rx = ctx.sample_x(rs);
            p.line_segment([pos2(rx, lane.top()), pos2(rx, lane.bottom())], Stroke::new(1.0, theme::pal().caution));
        }
        // Right-drag ghost outline preview.
        if let Some(rd) = &self.right_drag
            && rd.active
            && rd.target_track == id
        {
            let gx0 = ctx.sample_x((rd.focus_start + rd.target_delta).max(0));
            let gw = ((rd.focus_len as f64 / ctx.fm.rate_hz) as f32 * ctx.fm.pps).max(6.0);
            let gr = Rect::from_min_size(pos2(gx0, lane.top() + theme::metrics().space_xs), vec2(gw, row_h - theme::metrics().space_s));
            p.rect_filled(gr, 2.0, theme::pal().accent_fill);
            p.rect_stroke(gr, 2.0, Stroke::new(2.0, theme::pal().accent), StrokeKind::Inside);
        }
        // Live drag-and-drop highlight on the hovered track lane and drop time cursor.
        if let Some(dpos) = ctx.drop_hover
            && row.contains(dpos)
        {
            p.rect_filled(lane, 0.0, theme::pal().accent_fill);
            p.rect_stroke(lane, 0.0, Stroke::new(2.0, theme::pal().accent), StrokeKind::Inside);
            let dx = if dpos.x >= lane.left() { dpos.x.min(lane.right()) } else { ctx.ph_x };
            p.line_segment([pos2(dx, lane.top()), pos2(dx, lane.bottom())], Stroke::new(2.0, theme::pal().accent));
        }
    }
}
