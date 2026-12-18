//! Drag-and-drop targeting and file/document insertion onto multitrack lanes on `MtView`.

use std::path::PathBuf;

use wavcraft_core::Document;
use wavcraft_core::multitrack::soundcraft_model::TrackId;

use super::super::state::MtView;

impl MtView {
    /// Resolve a screen position into `(TrackId, seconds)` when hovering over a multitrack track
    /// (or anywhere inside the multitrack canvas, falling back to the selected or first track).
    pub fn drop_target_at(&self, pos: egui::Pos2) -> Option<(TrackId, f64)> {
        for &(id, row, lane) in &self.last_rows {
            if row.contains(pos) {
                let at = if pos.x >= lane.left() {
                    f64::from(pos.x - lane.left() + self.scroll_x) / f64::from(self.px_per_sec.max(1.0))
                } else {
                    self.playhead_secs()
                };
                return Some((id, at.max(0.0)));
            }
        }
        if let Some(canvas) = self.last_canvas_rect
            && canvas.contains(pos)
            && let Some(&(fallback_id, _, first_lane)) =
                self.last_rows.iter().find(|&&(id, _, _)| self.selected == Some(id)).or_else(|| self.last_rows.first())
        {
            let at = if pos.x >= first_lane.left() {
                f64::from(pos.x - first_lane.left() + self.scroll_x) / f64::from(self.px_per_sec.max(1.0))
            } else {
                self.playhead_secs()
            };
            return Some((fallback_id, at.max(0.0)));
        }
        None
    }

    /// Insert one or more audio files onto consecutive tracks starting at the selected track
    /// (creating extra stereo tracks automatically if needed).
    pub fn insert_files_on_tracks(&mut self, paths: &[PathBuf]) -> Result<(), String> {
        self.insert_files_on_tracks_at(paths, None)
    }

    /// Insert one or more audio files onto consecutive tracks starting at `target` (or the
    /// selected track at the playhead when `target` is `None`).
    pub fn insert_files_on_tracks_at(&mut self, paths: &[PathBuf], target: Option<(TrackId, f64)>) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        self.ensure_session();
        let Some(mt) = &mut self.mt else { return Err("no multitrack session".to_string()) };
        let ids = mt.track_ids();
        let (target_track, at) = match target {
            Some((tid, sec)) => (Some(tid), sec.max(0.0)),
            None => (self.selected, mt.playhead_seconds()),
        };
        let start_idx = target_track.and_then(|sel| ids.iter().position(|id| *id == sel)).unwrap_or(0);
        for (offset, path) in paths.iter().enumerate() {
            while mt.track_ids().len() <= start_idx + offset {
                if let Err(e) = mt.add_track(None, 2) {
                    let msg = e.to_string();
                    self.message = Some(msg.clone());
                    return Err(msg);
                }
            }
            let Some(tid) = mt.track_ids().get(start_idx + offset).copied() else {
                let msg = "no track available".to_string();
                self.message = Some(msg.clone());
                return Err(msg);
            };
            if let Err(e) = mt.add_clip_file(tid, path, at) {
                let msg = e.to_string();
                self.message = Some(msg.clone());
                return Err(msg);
            }
            self.selected = Some(tid);
        }
        self.message = None;
        Ok(())
    }

    /// Insert an open Waveform `Document` onto `target` (or the selected track at the playhead).
    pub fn insert_document_at(&mut self, doc: &Document, target: Option<(TrackId, f64)>) -> Result<(), String> {
        self.ensure_session();
        let Some(mt) = &mut self.mt else { return Err("no multitrack session".to_string()) };
        let (tid, at) = match target {
            Some((tid, sec)) if mt.session.track(tid).is_some() => (tid, sec.max(0.0)),
            _ => {
                let Some(tid) = self.selected.filter(|id| mt.session.track(*id).is_some()).or_else(|| mt.track_ids().first().copied()) else {
                    let msg = "no track available".to_string();
                    self.message = Some(msg.clone());
                    return Err(msg);
                };
                (tid, mt.playhead_seconds())
            }
        };
        if let Err(e) = mt.add_clip_document(tid, doc, at) {
            let msg = e.to_string();
            self.message = Some(msg.clone());
            return Err(msg);
        }
        self.selected = Some(tid);
        self.message = None;
        Ok(())
    }
}
