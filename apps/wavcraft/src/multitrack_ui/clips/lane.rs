//! Per-lane clip loop, edge trim handles, and tool-aware clip hit-testing.

use egui::{Rect, Sense, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{Clip, ClipId, TrackId};

use crate::theme;

use super::super::menu;
use super::super::ruler::{collect_snap_targets, snap_sample};
use super::super::state::{FrameActions, FrameMetrics, MtTool, MtView, RightClipDrag};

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
        let id = ctx.id;
        let lane = ctx.lane;
        let fm = ctx.fm;
        let sec_at = |x: f32| (f64::from(x - lane.left() + fm.scroll_x) / f64::from(fm.pps)).max(0.0);
        let time_tool = self.tool == MtTool::TimeSelection;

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

            // Non-destructive clip edge trim handles (6 px on left & right edges, Move/TimeSelection only).
            let edge_w = 6.0_f32;
            let mut trimming = false;
            if matches!(self.tool, MtTool::Move | MtTool::TimeSelection) && !c.time_locked && cr.width() > 18.0 {
                let left_edge = Rect::from_min_max(cr.left_top(), pos2(cr.left() + edge_w, cr.bottom())).intersect(lane);
                let right_edge = Rect::from_min_max(pos2(cr.right() - edge_w, cr.top()), cr.right_bottom()).intersect(lane);
                if left_edge.width() > 1.0 {
                    let lresp = ui
                        .interact(left_edge, ui.id().with(("clip_trim_l", id.0, c.id.0)), Sense::drag())
                        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                    if lresp.drag_started()
                        && let Some(pos) = lresp.interact_pointer_pos()
                    {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        self.clip_trim = Some((id, c.id, true, c.start, pos.x));
                    }
                    if lresp.dragged()
                        && let Some((tt, tc, is_start, orig_edge, start_x)) = self.clip_trim
                        && tt == id
                        && tc == c.id
                        && is_start
                        && let Some(pos) = lresp.interact_pointer_pos()
                    {
                        let delta_secs = f64::from(pos.x - start_x) / f64::from(fm.pps);
                        let raw = (orig_edge + (delta_secs * fm.rate_hz).round() as i64).max(0);
                        let target = if fm.snap_enabled {
                            let targets = collect_snap_targets(mt, &[c.id], fm.ph_samples);
                            let (s, hit) = snap_sample(raw, &targets, fm.pps, fm.rate_hz);
                            self.snap_guide = hit;
                            s
                        } else {
                            self.snap_guide = None;
                            raw
                        };
                        actions.trim_clip_to = Some((id, c.id, true, target));
                        trimming = true;
                    }
                    if lresp.drag_stopped() {
                        self.clip_trim = None;
                        self.snap_guide = None;
                        actions.trim_ended = true;
                    }
                }
                if right_edge.width() > 1.0 {
                    let rresp = ui
                        .interact(right_edge, ui.id().with(("clip_trim_r", id.0, c.id.0)), Sense::drag())
                        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                    if rresp.drag_started()
                        && let Some(pos) = rresp.interact_pointer_pos()
                    {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        self.clip_trim = Some((id, c.id, false, c.end(), pos.x));
                    }
                    if rresp.dragged()
                        && let Some((tt, tc, is_start, orig_edge, start_x)) = self.clip_trim
                        && tt == id
                        && tc == c.id
                        && !is_start
                        && let Some(pos) = rresp.interact_pointer_pos()
                    {
                        let delta_secs = f64::from(pos.x - start_x) / f64::from(fm.pps);
                        let raw = (orig_edge + (delta_secs * fm.rate_hz).round() as i64).max(c.start + 1);
                        let target = if fm.snap_enabled {
                            let targets = collect_snap_targets(mt, &[c.id], fm.ph_samples);
                            let (s, hit) = snap_sample(raw, &targets, fm.pps, fm.rate_hz);
                            self.snap_guide = hit;
                            s
                        } else {
                            self.snap_guide = None;
                            raw
                        };
                        actions.trim_clip_to = Some((id, c.id, false, target));
                        trimming = true;
                    }
                    if rresp.drag_stopped() {
                        self.clip_trim = None;
                        self.snap_guide = None;
                        actions.trim_ended = true;
                    }
                }
            }

            // Tool-aware clip interaction (strictly clipped to `vis_cr`).
            if self.tool == MtTool::Marquee {
                // In Marquee mode, let the lane receive 2D marquee drags cleanly.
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
            let title_move = Rect::from_min_max(pos2(inner.left(), title_bar.top()), pos2(inner.right(), title_bar.bottom())).intersect(lane);
            let body_area = Rect::from_min_max(pos2(inner.left(), title_bar.bottom()), pos2(inner.right(), cr.bottom())).intersect(lane);
            let hover = match self.tool {
                MtTool::Razor => "click to split clip (Shift+click splits all tracks)",
                MtTool::Slip => "drag horizontally to slip audio inside clip boundaries",
                MtTool::TimeSelection => "drag title bar to move, drag body to select time, drag edges to trim",
                _ => "drag to move (Alt+drag to copy, right-drag for options), drag edges to trim, double-click for Waveform",
            };
            let move_rect = if time_tool { title_move } else { inner };
            let mut move_resp =
                ui.interact(move_rect, ui.id().with(("clip", c.id.0)), Sense::click_and_drag()).on_hover_text(format!("{} ({hover})", c.name));
            if self.tool == MtTool::Razor {
                move_resp = move_resp.on_hover_cursor(egui::CursorIcon::Crosshair);
            } else if self.tool == MtTool::Slip {
                move_resp = move_resp.on_hover_cursor(egui::CursorIcon::Grab);
            }
            let cresp = if time_tool && body_area.width() > 1.0 && body_area.height() > 1.0 {
                move_resp.union(ui.interact(body_area, ui.id().with(("clip-body", c.id.0)), Sense::click()))
            } else {
                move_resp
            };

            if self.tool == MtTool::Razor {
                if cresp.clicked()
                    && let Some(pp) = cresp.interact_pointer_pos()
                {
                    let raw = (sec_at(pp.x) * fm.rate_hz).round() as i64;
                    let at = ctx.razor_hover_sample.unwrap_or(raw);
                    let all_tracks = ui.input(|i| i.modifiers.shift);
                    actions.razor_split = Some((id, c.id, at, all_tracks));
                }
                continue;
            }

            if cresp.clicked() {
                self.selected = Some(id);
                self.sel_clip = Some((id, c.id));
                if time_tool && let Some(pp) = cresp.interact_pointer_pos() {
                    let sec = sec_at(pp.x);
                    let _ = (mt.set_playhead(sec), mt.set_selection(sec, sec));
                }
                let add = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                match self.sel_clips.iter().position(|x| *x == c.id) {
                    Some(pos) if add => {
                        self.sel_clips.remove(pos);
                    }
                    None if add => self.sel_clips.push(c.id),
                    _ => self.sel_clips = vec![c.id],
                }
            }

            // Right-button press on a clip: track potential right-drag (Move/Copy/Copy Unique).
            let sec_pressed_here =
                ui.input(|i| i.pointer.secondary_pressed()) && ui.input(|i| i.pointer.hover_pos()).is_some_and(|hp| move_rect.contains(hp));
            if sec_pressed_here && self.right_drag.is_none() {
                self.selected = Some(id);
                self.sel_clip = Some((id, c.id));
                if !self.sel_clips.contains(&c.id) {
                    self.sel_clips = vec![c.id];
                }
                if let Some(press) = ui.input(|i| i.pointer.hover_pos()) {
                    let group = |cid: ClipId| if self.suspend_groups { vec![cid] } else { mt.group_members(cid) };
                    let mut ids_drag: Vec<ClipId> = self.sel_clips.iter().flat_map(|x| group(*x)).collect();
                    ids_drag.extend(group(c.id));
                    ids_drag.sort_by_key(|x| x.0);
                    ids_drag.dedup();
                    self.right_drag = Some(RightClipDrag {
                        track: id,
                        clips: ids_drag,
                        press,
                        cur: press,
                        active: false,
                        focus_start: c.start,
                        focus_len: c.length,
                        target_track: id,
                        target_delta: 0,
                    });
                }
            }

            if !trimming
                && cresp.drag_started()
                && ui.input(|i| i.pointer.primary_down())
                && let Some(press) = ui.input(|i| i.pointer.press_origin()).or_else(|| cresp.interact_pointer_pos())
            {
                self.selected = Some(id);
                self.sel_clip = Some((id, c.id));
                if !self.sel_clips.contains(&c.id) {
                    self.sel_clips = vec![c.id];
                }
                if self.tool == MtTool::Slip {
                    actions.slip_begin = Some((c.id, press.x));
                } else {
                    let alt_copy = ui.input(|i| i.modifiers.alt);
                    actions.drag_begin = Some((c.id, id, press, alt_copy));
                }
            }
            if cresp.double_clicked() && self.tool == MtTool::Move {
                self.edit_request = Some((id, ci + 1));
            }

            // Context menu opens on regular right-click (suppressed when a right-drag happened).
            if self.right_drop_menu.is_none() && self.right_drag.as_ref().is_none_or(|rd| !rd.active) {
                let facts = menu::facts(c, mt.session.edit.playhead, mt.session.edit.selection);
                cresp.context_menu(|ui| {
                    if let Some(cmd) = menu::clip_menu(ui, ctx.menu_state, &facts) {
                        actions.pending = Some(cmd);
                    }
                });
            }
        }
    }
}
