//! Marquee drag selection and post-lane clip interactions (Razor, Slip, Move, right-drag, trim).

use egui::{Rect, Stroke, StrokeKind};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{ClipContent, ClipId, TrackId, TrackKind};

use crate::theme;

use super::super::menu;
use super::super::ruler::{collect_snap_targets, snap_sample};
use super::super::state::{ClipDrag, FrameActions, FrameMetrics, MtView, RightDropMenu, SlipDrag, note};

impl MtView {
    /// Paint 2D Marquee drag box over the viewport while active, and commit selection on release.
    pub(in crate::multitrack_ui) fn handle_marquee_drag(&mut self, ui: &egui::Ui, mt: &mut Multitrack, ruler_lane: Rect, fm: &FrameMetrics) {
        let Some(mut md) = self.marquee_drag.clone() else { return };
        let (down, pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
        if let Some(pt) = pos {
            md.cur = pt;
        }
        let box_rect = Rect::from_two_pos(md.origin, md.cur);
        ui.painter().rect_filled(box_rect, 0.0, theme::pal().accent_fill);
        ui.painter().rect_stroke(box_rect, 0.0, Stroke::new(1.5, theme::pal().accent), StrokeKind::Inside);
        if down {
            self.marquee_drag = Some(md);
        } else {
            // Commit 2D marquee selection: set time selection + pick all intersecting clips.
            let t0 = f64::from(((box_rect.left() - ruler_lane.left() + self.scroll_x) / fm.pps).max(0.0));
            let t1 = f64::from(((box_rect.right() - ruler_lane.left() + self.scroll_x) / fm.pps).max(0.0));
            let (s0, s1) = ((t0.min(t1) * fm.rate_hz).round() as i64, (t0.max(t1) * fm.rate_hz).round() as i64);
            let _ = mt.set_selection(t0.min(t1), t0.max(t1));
            let mut picked = Vec::new();
            for &(tid, row, _) in &self.last_rows {
                if row.bottom() < box_rect.top() || row.top() > box_rect.bottom() {
                    continue;
                }
                if let Some(tr) = mt.session.track(tid) {
                    for c in tr.clips() {
                        if mt.clip_visible(c.id) && c.start < s1 && c.end() > s0 {
                            picked.push(c.id);
                        }
                    }
                }
            }
            self.sel_clip = picked.first().and_then(|cid| Some((mt.clip_track(*cid)?, *cid)));
            self.sel_clips = picked;
            self.marquee_drag = None;
        }
    }

    /// Apply post-lane clip interactions: Razor split, Slip drag, Move/Alt+drag copy, right-drag +
    /// drop popup, and clip edge trim.
    pub(in crate::multitrack_ui) fn handle_clip_interactions(
        &mut self,
        ui: &egui::Ui,
        ctx: &egui::Context,
        mt: &mut Multitrack,
        fm: &FrameMetrics,
        actions: &mut FrameActions,
    ) {
        // Handle Razor click split.
        if let Some((tid, cid, at, all_tracks)) = actions.razor_split {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            if all_tracks {
                mt.split_all_at(at);
            } else {
                note(&mut actions.failure, mt.split_clip(tid, cid, at).map(|_| ()));
            }
            if self.undo.last().is_some_and(|s| s.matches(mt)) {
                self.undo.pop();
            }
        }

        // Handle Slip tool drag (Y).
        if let Some((cid, press_x)) = actions.slip_begin
            && let Some(c) = mt.clip(cid)
            && let ClipContent::Audio { source, offset } = c.content
        {
            let src_frames = mt.session.pool.get(source).map_or(0, |a| a.frames() as i64);
            let max_off = (src_frames - c.length).max(0);
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            self.slip_drag = Some(SlipDrag { clip: cid, press_x, orig_offset: offset, max_offset: max_off });
        }
        if let Some(sd) = self.slip_drag.clone() {
            let (down, pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
            if let Some(pt) = pos {
                let delta_samples = (f64::from(pt.x - sd.press_x) / f64::from(fm.pps) * fm.rate_hz).round() as i64;
                // Dragging right reveals earlier audio (decreases source offset), matching DAW Slip conventions.
                let next_off = (sd.orig_offset - delta_samples).clamp(0, sd.max_offset);
                if let Some(cm) = mt.session.find_clip_mut(sd.clip)
                    && let ClipContent::Audio { offset, .. } = &mut cm.content
                {
                    *offset = next_off;
                }
            }
            if !down {
                self.slip_drag = None;
                if self.undo.last().is_some_and(|s| s.matches(mt)) {
                    self.undo.pop();
                }
            }
        }

        // Handle Move / Alt+drag copy.
        if let Some((mut clip, track, press, alt_copy)) = actions.drag_begin {
            let group = |c: ClipId| if self.suspend_groups { vec![c] } else { mt.group_members(c) };
            let mut ids: Vec<ClipId> = self.sel_clips.iter().flat_map(|c| group(*c)).collect();
            ids.extend(group(clip));
            ids.sort_by_key(|c| c.0);
            ids.dedup();
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            if alt_copy {
                let earliest = ids.iter().filter_map(|c| mt.clip(*c)).map(|c| c.start).min().unwrap_or(0);
                let top_track = mt.session.tracks.iter().find(|t| t.clips().iter().any(|c| ids.contains(&c.id))).map_or(track, |t| t.id);
                if let Ok(made) = mt.duplicate_clips_to(&ids, top_track, earliest, false)
                    && !made.is_empty()
                {
                    ids = made.clone();
                    clip = made[0];
                    self.sel_clips = made;
                    if let Some(t) = mt.clip_track(clip) {
                        self.sel_clip = Some((t, clip));
                    }
                }
            }
            let focus_start = mt.clip(clip).map_or(0, |c| c.start);
            let focus_len = mt.clip(clip).map_or(0, |c| c.length);
            let moving = ids.into_iter().filter_map(|c| Some((c, mt.clip_track(c)?, mt.clip(c)?.start))).collect();
            self.clip_drag = Some(ClipDrag { clip, track, press, focus_start, focus_len, moving });
        }
        if let Some(d) = self.clip_drag.clone() {
            let (down, pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
            if let Some(p) = pos {
                let raw_delta = (f64::from(p.x - d.press.x) / f64::from(fm.pps) * fm.rate_hz).round() as i64;
                let moving_ids: Vec<ClipId> = d.moving.iter().map(|(c, _, _)| *c).collect();
                let delta = if fm.snap_enabled {
                    let targets = collect_snap_targets(mt, &moving_ids, fm.ph_samples);
                    let cand_start = (d.focus_start + raw_delta).max(0);
                    let cand_end = cand_start + d.focus_len;
                    let (s_snapped, s_hit) = snap_sample(cand_start, &targets, fm.pps, fm.rate_hz);
                    let (e_snapped, e_hit) = snap_sample(cand_end, &targets, fm.pps, fm.rate_hz);
                    match (s_hit, e_hit) {
                        (Some(sh), Some(eh)) => {
                            if (cand_start - sh).abs() <= (cand_end - eh).abs() {
                                self.snap_guide = Some(sh);
                                s_snapped - d.focus_start
                            } else {
                                self.snap_guide = Some(eh);
                                (e_snapped - d.focus_len).max(0) - d.focus_start
                            }
                        }
                        (Some(sh), None) => {
                            self.snap_guide = Some(sh);
                            s_snapped - d.focus_start
                        }
                        (None, Some(eh)) => {
                            self.snap_guide = Some(eh);
                            (e_snapped - d.focus_len).max(0) - d.focus_start
                        }
                        (None, None) => {
                            self.snap_guide = None;
                            raw_delta
                        }
                    }
                } else {
                    self.snap_guide = None;
                    raw_delta
                };
                let kind = mt.session.track(d.track).map_or(TrackKind::Audio, |t| t.kind);
                let order = mt.clip_tracks(kind);
                let rows: Vec<&(TrackId, Rect, Rect)> = self.last_rows.iter().filter(|(t, _, _)| order.contains(t)).collect();
                let under = rows.iter().find(|(_, r, _)| p.y < r.bottom()).or(rows.last()).map(|(t, _, _)| *t);
                let at = |t: TrackId| order.iter().position(|x| *x == t);
                let shift = match (under.and_then(at), at(d.track)) {
                    (Some(to), Some(from)) => to as isize - from as isize,
                    _ => 0,
                };
                let idx: Vec<isize> = d.moving.iter().filter_map(|(_, t, _)| at(*t)).map(|i| i as isize).collect();
                let (lo, hi) = (idx.iter().copied().min().unwrap_or(0), idx.iter().copied().max().unwrap_or(0));
                let shift = shift.max(-lo).min((order.len() as isize - 1 - hi).max(-lo));
                for (c, t, start) in &d.moving {
                    let to = at(*t).and_then(|i| order.get((i as isize + shift) as usize)).copied().unwrap_or(*t);
                    note(&mut actions.failure, mt.move_clip(*c, to, (start + delta).max(0)));
                }
                if let Some(t) = mt.clip_track(d.clip) {
                    self.selected = Some(t);
                    self.sel_clip = Some((t, d.clip));
                }
            }
            if !down {
                self.clip_drag = None;
                self.snap_guide = None;
                if self.undo.last().is_some_and(|s| s.matches(mt)) {
                    self.undo.pop();
                }
            }
        }

        // Handle right-button drag on a clip -> ghost preview + drop popup (Move / Copy / Copy Unique).
        if let Some(mut rd) = self.right_drag.clone() {
            let (down, pos) = ui.input(|i| (i.pointer.secondary_down(), i.pointer.interact_pos().or_else(|| i.pointer.hover_pos())));
            if let Some(p) = pos {
                rd.cur = p;
                if !rd.active && p.distance(rd.press) > 5.0 {
                    rd.active = true;
                }
                if rd.active {
                    let raw_delta = (f64::from(p.x - rd.press.x) / f64::from(fm.pps) * fm.rate_hz).round() as i64;
                    let delta = if fm.snap_enabled {
                        let targets = collect_snap_targets(mt, &rd.clips, fm.ph_samples);
                        let cand = (rd.focus_start + raw_delta).max(0);
                        let (snapped, hit) = snap_sample(cand, &targets, fm.pps, fm.rate_hz);
                        self.snap_guide = hit;
                        snapped - rd.focus_start
                    } else {
                        self.snap_guide = None;
                        raw_delta
                    };
                    rd.target_delta = delta;
                    if let Some(&(tid, _, _)) = self.last_rows.iter().find(|(_, r, _)| p.y < r.bottom()).or(self.last_rows.last()) {
                        rd.target_track = tid;
                    }
                }
            }
            if down {
                self.right_drag = Some(rd);
            } else {
                self.snap_guide = None;
                if rd.active {
                    self.right_drop_menu = Some(RightDropMenu {
                        pos: rd.cur,
                        clips: rd.clips,
                        orig_track: rd.track,
                        target_track: rd.target_track,
                        delta_samples: rd.target_delta,
                    });
                }
                self.right_drag = None;
            }
        }

        // Show right-drag drop popup ("Move Here" / "Copy Here" / "Copy Unique Here").
        if let Some(dm) = self.right_drop_menu.clone() {
            let mut close_dm = false;
            egui::Area::new(egui::Id::new("mt-right-drop-popup")).fixed_pos(dm.pos).order(egui::Order::Foreground).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(140.0);
                    if ui.button("Move Here").clicked() {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        let order = mt.clip_tracks(TrackKind::Audio);
                        let at = |t: TrackId| order.iter().position(|x| *x == t);
                        let shift = match (at(dm.target_track), at(dm.orig_track)) {
                            (Some(to), Some(from)) => to as isize - from as isize,
                            _ => 0,
                        };
                        for cid in &dm.clips {
                            if let (Some(from_t), Some(cl)) = (mt.clip_track(*cid), mt.clip(*cid).cloned()) {
                                let to = at(from_t)
                                    .and_then(|i| usize::try_from(i as isize + shift).ok())
                                    .and_then(|i| order.get(i).copied())
                                    .unwrap_or(dm.target_track);
                                note(&mut actions.failure, mt.move_clip(*cid, to, (cl.start + dm.delta_samples).max(0)));
                            }
                        }
                        close_dm = true;
                    }
                    if ui.button("Copy Here").clicked() {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        let earliest = dm.clips.iter().filter_map(|c| mt.clip(*c)).map(|c| c.start).min().unwrap_or(0);
                        match mt.duplicate_clips_to(&dm.clips, dm.target_track, (earliest + dm.delta_samples).max(0), false) {
                            Ok(made) => {
                                self.sel_clip = made.first().and_then(|c| Some((mt.clip_track(*c)?, *c)));
                                self.sel_clips = made;
                            }
                            Err(e) => actions.failure = Some(e.to_string()),
                        }
                        close_dm = true;
                    }
                    if ui.button("Copy Unique Here").clicked() {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        let earliest = dm.clips.iter().filter_map(|c| mt.clip(*c)).map(|c| c.start).min().unwrap_or(0);
                        match mt.duplicate_clips_to(&dm.clips, dm.target_track, (earliest + dm.delta_samples).max(0), true) {
                            Ok(made) => {
                                self.sel_clip = made.first().and_then(|c| Some((mt.clip_track(*c)?, *c)));
                                self.sel_clips = made;
                            }
                            Err(e) => actions.failure = Some(e.to_string()),
                        }
                        close_dm = true;
                    }
                    ui.separator();
                    if ui.button("Cancel").clicked() {
                        close_dm = true;
                    }
                });
            });
            if close_dm || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.right_drop_menu = None;
            }
        }

        if let Some((tid, cid, is_start, new_edge)) = actions.trim_clip_to {
            let looped = mt.is_clip_looped(cid);
            if let Some(tr) = mt.session.track_mut(tid) {
                for pl in &mut tr.playlists {
                    if let Some(clip) = pl.clips.iter_mut().find(|c| c.id == cid) {
                        if is_start {
                            clip.trim_start_to(new_edge);
                        } else if looped {
                            clip.length = (new_edge - clip.start).max(1);
                        } else {
                            clip.trim_end_to(new_edge);
                        }
                    }
                    pl.sort();
                }
            }
        }
    }
}
