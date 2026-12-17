//! Session lifecycle, file/document insertion, effects rack integration, and source helpers on `MtView`.

use std::path::PathBuf;

use wavcraft_core::Document;
use wavcraft_core::multitrack::soundcraft_model::{BitDepthSetting, ChannelFormat, ClipId, SourceId, TrackId, TrackKind};
use wavcraft_core::multitrack::{MtError, Multitrack, bit_depth_from_bits, bits_of};
use wavcraft_core::{session_file, sesx};

use crate::mt_rack::MtRackAction;

use super::menu::{MtRequest, MtSnapshot};
use super::state::{MAX_ROW_H, MIN_ROW_H, MtView, NewDialog};

impl MtView {
    /// The session generation: it changes each time a session is loaded in place of another (f116, #979).
    pub fn session_gen(&self) -> u64 {
        self.session_gen
    }

    /// What Mixdown needs: the session and the options (`selected_only`: just the picked clips).
    pub fn mixdown_input(
        &self,
        selected_only: bool,
        normalize_db: Option<f32>,
    ) -> Result<(wavcraft_core::multitrack::soundcraft_model::Session, wavcraft_core::mixdown::MixdownOptions), MtError> {
        let mt = self.mt.as_ref().ok_or_else(|| MtError("no session: File > New > Multitrack Session first".into()))?;
        let only_clips = selected_only.then(|| self.sel_clips.clone());
        if selected_only && self.sel_clips.is_empty() {
            return Err(MtError("no clips are selected: click clips in the Multitrack editor first".into()));
        }
        Ok((mt.session.clone(), wavcraft_core::mixdown::MixdownOptions { only_clips, normalize_db, range: None, ..Default::default() }))
    }

    /// Open the New Multitrack Session dialog (as Audition's: the name starts empty, OK waits for one,
    /// and the folder, rate, depth and mix start as last time).
    pub fn open_dialog(&mut self) {
        let folder = self
            .last_new_folder
            .clone()
            .or_else(|| dirs::document_dir().map(|d| d.join("WavCraft")))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (rate, bits, five_one) = self.last_new_format;
        self.dialog = Some(NewDialog { name: String::new(), folder, rate, bits, five_one, focus_name: true });
        self.message = None;
    }

    /// File › Save Session (`as_new` false: to the file it came from, asking only when it has none)
    /// or Save Session As…; supports both `.wcsession` and `.sesx`.
    pub fn save_session_dialog(&mut self, as_new: bool) {
        let Some(mt) = &mut self.mt else { return };
        let target = match (&mt.file, as_new) {
            (Some(f), false) => f.clone(),
            _ => {
                let is_sesx = mt.file.as_ref().is_some_and(|f| sesx::is_sesx_path(f));
                let default_ext = if is_sesx { sesx::SESX_EXTENSION } else { session_file::EXTENSION };
                let mut dlg = rfd::FileDialog::new();
                if is_sesx {
                    dlg = dlg.add_filter("SESX session", &[sesx::SESX_EXTENSION]).add_filter("WavCraft session", &[session_file::EXTENSION]);
                } else {
                    dlg = dlg.add_filter("WavCraft session", &[session_file::EXTENSION]).add_filter("SESX session", &[sesx::SESX_EXTENSION]);
                }
                dlg = dlg.set_file_name(format!("{}.{default_ext}", mt.name()));
                if let Some(dir) = mt.file.as_ref().and_then(|f| f.parent()) {
                    dlg = dlg.set_directory(dir);
                }
                match dlg.save_file() {
                    Some(p) => p,
                    None => return,
                }
            }
        };
        self.message = match mt.save_to(&target) {
            Ok(_) => None,
            Err(e) => Some(format!("Could not save the session: {e}")),
        };
    }

    /// File › Open Session… (supports `.sesx` and `.wcsession`).
    pub fn open_session_dialog(&mut self) -> Option<PathBuf> {
        let p = rfd::FileDialog::new()
            .add_filter("Multitrack sessions", &[sesx::SESX_EXTENSION, session_file::EXTENSION])
            .add_filter("SESX session", &[sesx::SESX_EXTENSION])
            .add_filter("WavCraft session", &[session_file::EXTENSION])
            .pick_file()?;
        self.open_session(&p).ok()?;
        Some(p)
    }

    /// Open a session file (`.wcsession` or `.sesx`); missing media opens offline and is reported in `message`.
    pub fn open_session(&mut self, path: &std::path::Path) -> Result<usize, MtError> {
        match Multitrack::open_from(path) {
            Ok((mt, offline)) => {
                self.track_heights.clear();
                for t in &mt.session.tracks {
                    if matches!(t.kind, TrackKind::Audio | TrackKind::Aux) {
                        self.track_heights.insert(t.id, t.height.points().clamp(MIN_ROW_H, MAX_ROW_H));
                    }
                }
                let end_s = mt.end_seconds();
                self.mt = Some(mt);
                self.session_gen = self.session_gen.wrapping_add(1);
                self.transport.stop();
                self.selected = None;
                self.sel_clip = None;
                self.sel_clips.clear();
                self.rename = None;
                self.peak_cache.clear();
                self.clip_drag = None;
                self.clip_trim = None;
                self.scroll_x = 0.0;
                if end_s > 1.0 && self.last_lane_width > 100.0 {
                    self.px_per_sec = ((self.last_lane_width - 24.0) / (end_s as f32 * 1.05)).clamp(4.0, 120.0);
                }
                self.show = true;
                self.message = (!offline.is_empty()).then(|| format!("Opened with {} file(s) offline: {}", offline.len(), offline.join("; ")));
                Ok(offline.len())
            }
            Err(e) => {
                self.message = Some(format!("Could not open the session: {e}"));
                Err(e)
            }
        }
    }

    pub(super) fn create_with_master(&mut self, name: &str, rate: u32, depth: BitDepthSetting, master: ChannelFormat) -> Result<(), MtError> {
        if self.recorder.is_some() {
            return Err(MtError("recording: stop it first (SREC stop) so the takes are placed, then start a new session".into()));
        }
        self.mt = Some(Multitrack::new_with_master(name, rate, depth, master)?);
        self.session_gen = self.session_gen.wrapping_add(1);
        self.transport.stop();
        self.selected = None;
        self.sel_clips.clear();
        self.rename = None;
        self.peak_cache.clear();
        self.clip_drag = None;
        self.scroll_x = 0.0;
        self.show = true;
        Ok(())
    }

    /// Make sure a Multitrack session exists (creating a ready 48 kHz 32-bit float session with 6
    /// tracks when none is open) so clicking the Multitrack tab lands directly on a usable timeline.
    pub fn ensure_session(&mut self) {
        if self.mt.is_some() {
            return;
        }
        self.sessions_made += 1;
        let name = format!("Untitled Session {}", self.sessions_made);
        let depth = bit_depth_from_bits(32).unwrap_or_default();
        if self.create_with_master(&name, 48_000, depth, ChannelFormat::Stereo).is_ok()
            && let Some(mt) = &mut self.mt
        {
            for i in 1..=6 {
                let _ = mt.add_track(Some(&format!("Track {i}")), 2);
            }
            self.selected = mt.track_ids().first().copied();
        }
    }

    pub fn session_summary(&self) -> Option<(String, u32, u32)> {
        self.mt.as_ref().map(|mt| (mt.name().to_string(), mt.rate(), bits_of(mt.session.bit_depth)))
    }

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

    /// Draw the Multitrack Track / Clip Effects Rack inside the docked Effects Rack panel.
    pub fn rack_ui(&mut self, ui: &mut egui::Ui) {
        if self.mt.is_none() {
            ui.weak("Open or create a Multitrack session to use Track and Clip Effects.");
            return;
        }
        let playing = self.transport.is_playing();
        let selected_track = self.selected;
        let sel_clips = self.sel_clips.clone();
        let pre = self.mt.as_ref().map(MtSnapshot::capture);
        let edited = if let Some(mt) = self.mt.as_mut() { self.rack.show(ui, mt, selected_track, &sel_clips, playing) } else { false };
        if edited
            && let (Some(snap), Some(mt)) = (pre, &self.mt)
            && !snap.matches(mt)
        {
            if self.undo_gen != self.session_gen {
                self.undo.clear();
                self.redo.clear();
                self.undo_gen = self.session_gen;
            }
            self.undo.push(snap);
            self.redo.clear();
            self.sync_live_playback();
        }
        let actions = std::mem::take(&mut self.rack.actions);
        for act in actions {
            match act {
                MtRackAction::TogglePlay => self.toggle_play(),
                MtRackAction::ApplyClipRack => self.apply_clip_rack(),
                MtRackAction::EditClipSlot(slot) => {
                    self.request = Some(MtRequest::OpenClipRackSlot(slot));
                }
            }
        }
    }

    /// Draw any open floating Track Insert parameter editor window.
    pub fn rack_windows(&mut self, ctx: &egui::Context) {
        if let Some(mt) = self.mt.as_mut()
            && self.rack.insert_editor_ui(ctx, mt)
        {
            self.sync_live_playback();
        }
    }

    /// Build an `EffectDialog` for a slot in the Multitrack Clip Effects Rack.
    pub fn clip_rack_dialog_for(&self, slot: usize) -> Option<crate::effect_dialog::EffectDialog> {
        let s = self.rack.clip_rack.slots.get(slot)?;
        let index = wavcraft_core::effects::all().iter().position(|e| Some(e.id()) == s.effect.as_deref())?;
        let mut d = crate::effect_dialog::EffectDialog::new(index as u16, Some(s.params.clone()))?;
        d.mt_clip_rack_slot = Some(slot);
        Some(d)
    }

    /// Store edited parameters back into a Multitrack Clip Effects Rack slot.
    pub fn set_clip_rack_slot_params(&mut self, slot: usize, index: u16, values: Vec<f64>) {
        if let Some(e) = wavcraft_core::effects::all().get(usize::from(index))
            && self.rack.clip_rack.slots.get(slot).and_then(|s| s.effect.as_deref()) == Some(e.id())
        {
            self.rack.clip_rack.slots[slot].params = values;
        }
    }

    fn apply_clip_rack(&mut self) {
        let targets: Vec<ClipId> = self.sel_clips.clone();
        if targets.is_empty() {
            self.rack.note = "Select an audio clip first.".to_string();
            return;
        }
        let cfg = self.rack.clip_rack.clone();
        self.checkpoint();
        let mut applied = 0usize;
        let mut err_msg = None;
        if let Some(mt) = self.mt.as_mut() {
            for cid in targets {
                match mt.apply_rack_to_clip(cid, &cfg) {
                    Ok(src) => {
                        self.peak_cache.remove(&src);
                        applied += 1;
                    }
                    Err(e) => {
                        err_msg = Some(e.to_string());
                        break;
                    }
                }
            }
        }
        self.drop_checkpoint_if_unchanged();
        if let Some(err) = err_msg {
            self.rack.note = err.clone();
            self.message = Some(err);
        } else if applied > 0 {
            self.rack.clip_rack.bypass();
            self.rack.note = format!("Applied to {applied} clip(s)");
            self.message = None;
            self.sync_live_playback();
        }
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

    /// The source of clip `i` (1-based) on the track `key` names, its name and its audio as a
    /// float WAV's bytes: what the app needs to open it in the Waveform editor (f116).
    pub fn clip_source_wav(&self, track: TrackId, i: usize) -> Result<(SourceId, String, Vec<u8>), MtError> {
        let mt = self.mt.as_ref().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
        let (_, src) = mt.clip_source(track, i)?;
        Ok((src, mt.source_name(src), mt.source_wav(src)?))
    }

    /// Put edited audio back as `source` (see `Multitrack::replace_source_audio`).
    pub fn replace_source(
        &mut self,
        source: SourceId,
        audio: wavcraft_core::multitrack::ModelBuffer,
    ) -> Result<wavcraft_core::multitrack::SourceChange, MtError> {
        let out = self.mt.as_mut().ok_or_else(|| MtError("no session".into()))?.replace_source_audio(source, audio)?;
        self.peak_cache.remove(&source);
        Ok(out)
    }

    /// The track a control word names (name or position).
    pub fn find_track(&self, key: &str) -> Result<TrackId, MtError> {
        self.mt.as_ref().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?.find_track(key)
    }
}
