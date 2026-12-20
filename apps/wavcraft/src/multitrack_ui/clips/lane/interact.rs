//! Tool-aware clip click, razor, slip, drag, right-drag, double-click, and context menu handling.

use egui::{Rect, Sense, pos2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{Clip, ClipId};

use crate::multitrack_ui::menu;
use crate::multitrack_ui::state::{FrameActions, MtTool, MtView, RightClipDrag};

use super::LaneClipCtx;

/// Return the tooltip hint describing how the active tool interacts with a clip.
fn clip_hover_hint(tool: MtTool) -> &'static str {
    match tool {
        MtTool::Razor => "click to split clip (Shift+click splits all tracks)",
        MtTool::Slip => "drag horizontally to slip audio inside clip boundaries",
        MtTool::TimeSelection => "drag title bar to move, drag body to select time, drag edges to trim",
        _ => "drag to move (Alt+drag to copy, right-drag for options), drag edges to trim, double-click for Waveform",
    }
}

impl MtView {
    /// Register tool-aware pointer interactions and context menu for a single visible clip.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn interact_clip(
        &mut self,
        ui: &mut egui::Ui,
        mt: &mut Multitrack,
        c: &Clip,
        ci: usize,
        cr: Rect,
        inner: Rect,
        title_bar: Rect,
        trimming: bool,
        ctx: &LaneClipCtx<'_>,
        actions: &mut FrameActions,
    ) {
        let id = ctx.id;
        let lane = ctx.lane;
        let fm = ctx.fm;
        let sec_at = |x: f32| (f64::from(x - lane.left() + fm.scroll_x) / f64::from(fm.pps)).max(0.0);
        let time_tool = self.tool == MtTool::TimeSelection;

        let title_move = Rect::from_min_max(pos2(inner.left(), title_bar.top()), pos2(inner.right(), title_bar.bottom())).intersect(lane);
        let body_area = Rect::from_min_max(pos2(inner.left(), title_bar.bottom()), pos2(inner.right(), cr.bottom())).intersect(lane);
        let move_rect = if time_tool { title_move } else { inner };
        let mut move_resp = ui.interact(move_rect, ui.id().with(("clip", c.id.0)), Sense::click_and_drag()).on_hover_text(format!(
            "{} ({})",
            c.name,
            clip_hover_hint(self.tool)
        ));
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
            return;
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

        self.handle_right_press(ui, mt, c, move_rect, ctx);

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

    /// Track a secondary button press on a clip to initiate a potential right-drag move/copy.
    fn handle_right_press(&mut self, ui: &mut egui::Ui, mt: &Multitrack, c: &Clip, move_rect: Rect, ctx: &LaneClipCtx<'_>) {
        let id = ctx.id;
        let sec_pressed_here =
            ui.input(|i| i.pointer.secondary_pressed()) && ui.input(|i| i.pointer.hover_pos()).is_some_and(|hp| move_rect.contains(hp));
        if !sec_pressed_here || self.right_drag.is_some() {
            return;
        }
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
}
