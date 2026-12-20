//! Right-button clip drag, drop popup menu (Move / Copy / Copy Unique), and clip edge trim.

use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{TrackId, TrackKind};

use crate::multitrack_ui::menu;
use crate::multitrack_ui::ruler::{collect_snap_targets, snap_sample};
use crate::multitrack_ui::state::{FrameActions, FrameMetrics, MtView, RightDropMenu, note};

impl MtView {
    /// Track an active right-button clip drag and open the drop popup menu on release.
    pub(super) fn handle_right_drag(&mut self, ui: &egui::Ui, mt: &Multitrack, fm: &FrameMetrics) {
        let Some(mut rd) = self.right_drag.clone() else { return };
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

    /// Render the right-drag drop popup ("Move Here" / "Copy Here" / "Copy Unique Here").
    pub(super) fn handle_right_drop_popup(&mut self, ctx: &egui::Context, mt: &mut Multitrack, actions: &mut FrameActions) {
        let Some(dm) = self.right_drop_menu.clone() else { return };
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

    /// Apply a pending clip edge trim request and re-sort the affected playlist.
    pub(super) fn handle_clip_trim(mt: &mut Multitrack, actions: &FrameActions) {
        let Some((tid, cid, is_start, new_edge)) = actions.trim_clip_to else { return };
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
