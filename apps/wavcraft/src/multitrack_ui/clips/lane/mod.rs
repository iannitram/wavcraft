//! Per-lane clip loop, edge trim handles, and tool-aware clip hit-testing.

mod interact;
mod trim;

use egui::{Rect, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{Clip, TrackId};

use crate::multitrack_ui::menu;
use crate::multitrack_ui::state::{FrameActions, FrameMetrics, MtTool, MtView};
use crate::theme;

/// Per-lane context passed into [`MtView::draw_lane_clips`].
pub(in crate::multitrack_ui) struct LaneClipCtx<'a> {
    pub(in crate::multitrack_ui) id: TrackId,
    pub(in crate::multitrack_ui) lane: Rect,
    pub(in crate::multitrack_ui) row_h: f32,
    pub(in crate::multitrack_ui) track_color: [u8; 3],
    pub(in crate::multitrack_ui) mute: bool,
    pub(in crate::multitrack_ui) razor_hover_sample: Option<i64>,
    pub(in crate::multitrack_ui) menu_state: &'a menu::MenuState,
    pub(in crate::multitrack_ui) fm: &'a FrameMetrics,
}

impl MtView {
    /// Paint every visible clip in a track lane and handle clip trim, click, drag, razor, slip,
    /// right-drag, double-click, and clip context menus.
    pub(in crate::multitrack_ui) fn draw_lane_clips(
        &mut self,
        ui: &mut egui::Ui,
        p: &egui::Painter,
        mt: &mut Multitrack,
        clips: &[Clip],
        ctx: &LaneClipCtx<'_>,
        actions: &mut FrameActions,
    ) {
        let lane = ctx.lane;
        let fm = ctx.fm;
        let edge_w = 6.0_f32;
        let shown: Vec<bool> = clips.iter().map(|c| mt.clip_visible(c.id)).collect();

        for (ci, c) in clips.iter().enumerate().filter(|(ci, _)| shown.get(*ci).copied().unwrap_or(false)) {
            let x0 = lane.left() + (c.start as f64 / fm.rate_hz) as f32 * fm.pps - fm.scroll_x;
            let w = ((c.length as f64 / fm.rate_hz) as f32 * fm.pps).max(4.0);
            let cr = Rect::from_min_size(pos2(x0, lane.top() + theme::metrics().line_width), vec2(w, ctx.row_h - theme::metrics().space_xs));
            if cr.right() < lane.left() || cr.left() > lane.right() {
                continue;
            }
            let vis_cr = cr.intersect(lane);
            let title_bar = self.paint_clip(p, mt, c, cr, ctx);
            let trimming = self.handle_edge_trims(ui, mt, c, cr, ctx, edge_w, actions);

            // In Marquee mode, let the lane receive 2D marquee drags cleanly.
            if self.tool == MtTool::Marquee {
                continue;
            }
            let inner = if matches!(self.tool, MtTool::Move | MtTool::TimeSelection) && !c.time_locked && cr.width() > 18.0 {
                cr.shrink2(vec2(edge_w, 0.0)).intersect(lane)
            } else {
                vis_cr
            };
            if inner.width() < 1.0 {
                continue;
            }
            self.interact_clip(ui, mt, c, ci, cr, inner, title_bar, trimming, ctx, actions);
        }
    }
}
