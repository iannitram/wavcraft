//! Session creation, opening, saving, and lifecycle dialogs on `MtView`.

use std::path::PathBuf;

use wavcraft_core::multitrack::soundcraft_model::{BitDepthSetting, ChannelFormat, TrackKind};
use wavcraft_core::multitrack::{MtError, Multitrack, bit_depth_from_bits};
use wavcraft_core::{session_file, sesx};

use super::super::state::{MAX_ROW_H, MIN_ROW_H, MtView, NewDialog};

/// Show the save dialog; `None` when the user cancels it.
#[cfg(not(test))]
fn ask_save_path(dialog: rfd::FileDialog) -> Option<PathBuf> {
    dialog.save_file()
}

/// Tests have nobody to answer a dialog: it is always cancelled.
#[cfg(test)]
fn ask_save_path(_: rfd::FileDialog) -> Option<PathBuf> {
    None
}

impl MtView {
    /// Open the New Multitrack Session dialog (as Audition's: the name starts empty, OK waits for one,
    /// and the folder, rate, depth and mix start as last time).
    pub fn open_dialog(&mut self) {
        let opened_on = self.current_mark();
        // Already up (the prompt was answered over it): what was typed stays.
        if let Some(d) = &mut self.dialog {
            d.opened_on = opened_on;
            return;
        }
        let folder = self
            .last_new_folder
            .clone()
            .or_else(|| dirs::document_dir().map(|d| d.join("WavCraft")))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (rate, bits, five_one) = self.last_new_format;
        self.dialog = Some(NewDialog { name: String::new(), folder, rate, bits, five_one, focus_name: true, opened_on });
        self.message = None;
    }

    /// File › Save Session (`as_new` false: to the file it came from, asking only when it has none)
    /// or Save Session As…; supports `.wcsession` and `.sesx`. Returns whether it was written.
    pub fn save_session_dialog(&mut self, as_new: bool) -> bool {
        let Some(mt) = &mut self.mt else { return false };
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
                match ask_save_path(dlg) {
                    Some(p) => p,
                    None => return false,
                }
            }
        };
        match mt.save_to(&target) {
            Ok(_) => {
                self.message = None;
                self.mark_saved();
                true
            }
            Err(e) => {
                self.message = Some(format!("Could not save the session: {e}"));
                false
            }
        }
    }

    /// The File › Open Session… file dialog (supports `.sesx` and `.wcsession`).
    pub fn pick_session_file() -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Multitrack sessions", &[sesx::SESX_EXTENSION, session_file::EXTENSION])
            .add_filter("SESX session", &[sesx::SESX_EXTENSION])
            .add_filter("WavCraft session", &[session_file::EXTENSION])
            .pick_file()
    }

    /// Open Session… from the empty Multitrack Editor (no session to lose).
    pub fn open_session_dialog(&mut self) -> Option<PathBuf> {
        let p = Self::pick_session_file()?;
        self.open_session(&p).ok()?;
        Some(p)
    }

    /// Open a session file (`.wcsession` or `.sesx`); missing media opens offline and is reported in `message`.
    pub fn open_session(&mut self, path: &std::path::Path) -> Result<usize, MtError> {
        if self.recorder.is_some() {
            let why = MtError("recording: stop it first (SREC stop) so the takes are placed, then open a session".into());
            self.message = Some(why.to_string());
            return Err(why);
        }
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
                self.mark_saved();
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

    pub(in super::super) fn create_with_master(
        &mut self,
        name: &str,
        rate: u32,
        depth: BitDepthSetting,
        master: ChannelFormat,
    ) -> Result<(), MtError> {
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
        self.mark_saved();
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
        self.mark_saved();
    }
}
