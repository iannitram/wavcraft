//! Razor split, Slip drag (Y), and Move / Alt+drag copy interactions.

use egui::Rect;
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{ClipContent, ClipId, TrackId, TrackKind};

use crate::multitrack_ui::menu;
use crate::multitrack_ui::ruler::{collect_snap_targets, snap_sample};
use crate::multitrack_ui::state::{ClipDrag, FrameActions, FrameMetrics, MtView, SlipDrag, note};

impl MtView {
    /// Apply Razor click splits and Slip tool (Y) horizontal source-offset drags.
    pub(super) fn handle_razor_and_slip(&mut self, ui: &egui::Ui, mt: &mut Multitrack, fm: &FrameMetrics, actions: &mut FrameActions) {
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
    }

    /// Begin and update primary-button clip move or Alt+drag copy operations with optional snapping.
    pub(super) fn handle_move_drag(&mut self, ui: &egui::Ui, mt: &mut Multitrack, fm: &FrameMetrics, actions: &mut FrameActions) {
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
                let delta = self.snap_move_delta(mt, &d, &moving_ids, raw_delta, fm);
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
    }

    /// Compute the snapped horizontal sample delta for a clip drag and update `self.snap_guide`.
    fn snap_move_delta(&mut self, mt: &Multitrack, d: &ClipDrag, moving_ids: &[ClipId], raw_delta: i64, fm: &FrameMetrics) -> i64 {
        if !fm.snap_enabled {
            self.snap_guide = None;
            return raw_delta;
        }
        let targets = collect_snap_targets(mt, moving_ids, fm.ph_samples);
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
    }
}
