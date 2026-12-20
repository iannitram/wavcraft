//! Non-destructive left and right clip edge trim handle interactions.

use egui::{Rect, Sense, pos2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::Clip;

use crate::multitrack_ui::menu;
use crate::multitrack_ui::ruler::{collect_snap_targets, snap_sample};
use crate::multitrack_ui::state::{FrameActions, MtTool, MtView};

use super::LaneClipCtx;

impl MtView {
    /// Handle left and right clip edge trim drag interactions, returning `true` while actively trimming.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn handle_edge_trims(
        &mut self,
        ui: &mut egui::Ui,
        mt: &mut Multitrack,
        c: &Clip,
        cr: Rect,
        ctx: &LaneClipCtx<'_>,
        edge_w: f32,
        actions: &mut FrameActions,
    ) -> bool {
        if !matches!(self.tool, MtTool::Move | MtTool::TimeSelection) || c.time_locked || cr.width() <= 18.0 {
            return false;
        }
        let lane = ctx.lane;
        let left_edge = Rect::from_min_max(cr.left_top(), pos2(cr.left() + edge_w, cr.bottom())).intersect(lane);
        let right_edge = Rect::from_min_max(pos2(cr.right() - edge_w, cr.top()), cr.right_bottom()).intersect(lane);

        let mut trimming = false;
        if left_edge.width() > 1.0 {
            trimming |= self.handle_trim_edge(ui, mt, c, left_edge, ctx, true, actions);
        }
        if right_edge.width() > 1.0 {
            trimming |= self.handle_trim_edge(ui, mt, c, right_edge, ctx, false, actions);
        }
        trimming
    }

    /// Interact with a single clip trim edge (`is_start` selects the left edge vs. right edge).
    #[allow(clippy::too_many_arguments)]
    fn handle_trim_edge(
        &mut self,
        ui: &mut egui::Ui,
        mt: &mut Multitrack,
        c: &Clip,
        edge_rect: Rect,
        ctx: &LaneClipCtx<'_>,
        is_start: bool,
        actions: &mut FrameActions,
    ) -> bool {
        let id = ctx.id;
        let fm = ctx.fm;
        let salt = if is_start { "clip_trim_l" } else { "clip_trim_r" };
        let resp = ui.interact(edge_rect, ui.id().with((salt, id.0, c.id.0)), Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if resp.drag_started()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            let orig_edge = if is_start { c.start } else { c.end() };
            self.clip_trim = Some((id, c.id, is_start, orig_edge, pos.x));
        }
        let mut trimming = false;
        if resp.dragged()
            && let Some((tt, tc, trim_start, orig_edge, start_x)) = self.clip_trim
            && tt == id
            && tc == c.id
            && trim_start == is_start
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let delta_secs = f64::from(pos.x - start_x) / f64::from(fm.pps);
            let min_sample = if is_start { 0 } else { c.start + 1 };
            let raw = (orig_edge + (delta_secs * fm.rate_hz).round() as i64).max(min_sample);
            let target = if fm.snap_enabled {
                let targets = collect_snap_targets(mt, &[c.id], fm.ph_samples);
                let (s, hit) = snap_sample(raw, &targets, fm.pps, fm.rate_hz);
                self.snap_guide = hit;
                s
            } else {
                self.snap_guide = None;
                raw
            };
            actions.trim_clip_to = Some((id, c.id, is_start, target));
            trimming = true;
        }
        if resp.drag_stopped() {
            self.clip_trim = None;
            self.snap_guide = None;
            actions.trim_ended = true;
        }
        trimming
    }
}
