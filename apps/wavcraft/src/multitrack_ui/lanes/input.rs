//! Pointer interaction, selection tools, and context menu handling for a Multitrack track lane.

use egui::{Rect, Sense};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::TrackId;

use super::super::menu;
use super::super::state::{FrameActions, MarqueeDrag, MtTool, MtView};
use super::row::RowDrawCtx;

impl MtView {
    /// Handle pointer clicks, drags, cursor hints, and right-click context menu on a track lane.
    pub(super) fn handle_lane_input(
        &mut self,
        ui: &mut egui::Ui,
        mt: &mut Multitrack,
        id: TrackId,
        lane: Rect,
        ctx: &RowDrawCtx<'_>,
        actions: &mut FrameActions,
    ) {
        // Timeline lane (clipped to `lane`, scrolled horizontally by `-scroll_x`).
        let mut lane_resp = ui.interact(lane, ui.id().with(("lane", id.0)), Sense::click_and_drag());
        if self.tool == MtTool::Razor || self.tool == MtTool::Marquee {
            lane_resp = lane_resp.on_hover_cursor(egui::CursorIcon::Crosshair);
        }
        let sec_at = |x: f32| (f64::from(x - lane.left() + ctx.fm.scroll_x) / f64::from(ctx.fm.pps)).max(0.0);
        let time_tool = self.tool == MtTool::TimeSelection;
        let marquee_tool = self.tool == MtTool::Marquee;
        if (lane_resp.clicked() || lane_resp.drag_started() || lane_resp.secondary_clicked()) && !time_tool && !marquee_tool {
            self.selected = Some(id);
            if !lane_resp.secondary_clicked() && !ui.input(|i| i.modifiers.shift || i.modifiers.command) && self.tool == MtTool::Move {
                self.sel_clip = None;
                self.sel_clips.clear();
            }
        }
        if lane_resp.clicked()
            && time_tool
            && let Some(pp) = lane_resp.interact_pointer_pos()
        {
            let sec = sec_at(pp.x);
            self.selected = Some(id);
            self.sel_clip = mt.visible_clip_at(id, sec).map(|c| (id, c));
            self.sel_clips = self.sel_clip.map(|(_, c)| c).into_iter().collect();
            let _ = (mt.set_playhead(sec), mt.set_selection(sec, sec));
        }
        if lane_resp.drag_started()
            && time_tool
            && let Some(origin) = ui.input(|i| i.pointer.press_origin()).or_else(|| lane_resp.interact_pointer_pos())
        {
            self.selected = Some(id);
            self.lane_drag = Some(sec_at(origin.x));
        }
        if lane_resp.dragged()
            && let (Some(a), Some(pp)) = (self.lane_drag, lane_resp.interact_pointer_pos())
        {
            let b = sec_at(pp.x);
            let _ = (mt.set_selection(a, b), mt.set_playhead(a.min(b)));
        }
        if lane_resp.drag_stopped() {
            self.lane_drag = None;
        }
        if lane_resp.drag_started()
            && marquee_tool
            && let Some(origin) = ui.input(|i| i.pointer.press_origin()).or_else(|| lane_resp.interact_pointer_pos())
        {
            self.selected = Some(id);
            self.marquee_drag = Some(MarqueeDrag { origin, cur: origin });
        }
        if lane_resp.clicked()
            && marquee_tool
            && let Some(pp) = lane_resp.interact_pointer_pos()
        {
            let sec = sec_at(pp.x);
            self.selected = Some(id);
            let _ = (mt.set_playhead(sec), mt.set_selection(sec, sec));
            self.sel_clip = None;
            self.sel_clips.clear();
        }
        lane_resp.context_menu(|ui| {
            if let Some(c) = menu::lane_menu(ui, ctx.menu_state) {
                actions.pending = Some(c);
            }
        });
    }
}
