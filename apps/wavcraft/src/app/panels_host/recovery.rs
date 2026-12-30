//! Session and take recovery, discard, usage, cleanup, and folder selection.

use crate::app::*;

impl WaveApp {
    /// Recover the `index`th session a crashed run left (Auto Save): its document and undo
    /// history come back as they were at the last journal. Refused while another file has
    /// unsaved changes, or one is opening.
    pub(in crate::app) fn recover_session(&mut self, index: usize, ctx: &egui::Context) -> Result<(), String> {
        if self.opening.is_some() || self.rebuilding.is_some() || self.saving.is_some() || self.open_blocked().is_some() {
            return Err("Wait for the current job to finish before recovering".to_string());
        }
        if self.unsaved() {
            return Err("Save or close the open file before recovering".to_string());
        }
        let dir = self.recovery.offers.get(index).map(|o| o.dir.clone()).ok_or_else(|| format!("no recoverable session {index}"))?;
        let store = self.store_options();
        let mut rec = wavcraft_core::autosave::recover(&dir, store).map_err(|e| format!("Could not recover: {e}"))?;
        let cap = History::default_cap(&self.sessions.path);
        // The file last saved to. A journal from before that was recorded names only the file first
        // opened, which may not be this document's any more: with no path, the first save asks.
        let file = rec.file();
        let known = file.is_some();
        let lost = std::mem::take(&mut rec.incomplete);
        let history = rec.into_history(cap).ok_or("Could not recover: the journal holds no steps")?;
        (self.doc_path, self.kept_type) = file.map_or_else(Default::default, |f| (f.path, f.kept));
        self.editor = Some(Editor::new(history));
        self.apply_snap();
        self.saved = None;
        self.doc_serial += 1;
        self.doc_id = self.doc_serial;
        self.doc = None;
        self.set_audio(None);
        self.selection = Selection::default();
        self.spectrum = None;
        self.fit_on_next_frame = true;
        self.recovery.remove(index);
        let how = if known { "File › Save keeps it" } else { "File › Save asks where to keep it" };
        self.report_recovered(how, &lost);
        log::info!(target: "wavcraft", "recovery: restored the session in {}", dir.display());
        self.rebuild(ctx);
        self.edit_picture = Default::default();
        Ok(())
    }

    /// Remove a crashed run's session folder the owner chose to discard.
    pub(in crate::app) fn recover_take(&mut self, index: usize, ctx: &egui::Context) -> Result<(), String> {
        if self.rec.is_active() {
            return Err("Stop recording before recovering a take".to_string());
        }
        if self.opening.is_some() || self.rebuilding.is_some() || self.saving.is_some() || self.open_blocked().is_some() {
            return Err("Wait for the current job to finish before recovering".to_string());
        }
        if self.unsaved() {
            return Err("Save or close the open file before recovering".to_string());
        }
        let take = self.recovery.takes.get(index).cloned().ok_or_else(|| format!("no recoverable take {index}"))?;
        let frames =
            wavcraft_core::take_recovery::repair_take(&take).map_err(|e| format!("Could not recover the take (it is kept as it is): {e}"))?;
        self.recovery.remove_take(index);
        log::info!(target: "wavcraft", "recovery: repaired take {} ({frames} frames), opening it", take.path.display());
        self.open(take.path, ctx);
        self.notice = Some("Recovered the interrupted take".to_string());
        Ok(())
    }

    /// Delete an unfinished take the owner chose to discard (after the window's second question).
    pub(in crate::app) fn discard_take(&mut self, index: usize) -> Result<(), String> {
        let take = self.recovery.takes.get(index).cloned().ok_or_else(|| format!("no recoverable take {index}"))?;
        wavcraft_core::take_recovery::discard_take(&take).map_err(|e| format!("Could not discard: {e}"))?;
        log::info!(target: "wavcraft", "recovery: discarded take {} at the owner's request", take.path.display());
        self.recovery.remove_take(index);
        Ok(())
    }

    /// Remove a crashed run's session folder the owner chose to discard.
    pub(in crate::app) fn discard_recovery(&mut self, index: usize) -> Result<(), String> {
        let dir = self.recovery.offers.get(index).map(|o| o.dir.clone()).ok_or_else(|| format!("no recoverable session {index}"))?;
        wavcraft_core::autosave::discard(&dir).map_err(|e| format!("Could not discard: {e}"))?;
        log::info!(target: "wavcraft", "recovery: discarded the session in {} at the owner's request", dir.display());
        self.recovery.remove(index);
        Ok(())
    }

    /// The disk figures the Preferences pages and `CACHE info` show.
    pub(in crate::app) fn session_usage(&self) -> wavcraft_core::sessions::Usage {
        wavcraft_core::sessions::usage(&self.sessions.path, self.settings.autosave_keep_days, std::time::SystemTime::now())
    }

    /// Clean up old sessions: only those of dead runs, idle for `days`, with nothing to recover
    /// (`wavcraft_core::sessions` has the rules). Returns what was removed.
    pub(in crate::app) fn cleanup_sessions(&mut self, days: u32) -> wavcraft_core::sessions::Cleanup {
        let done = wavcraft_core::sessions::cleanup(&self.sessions.path, days, std::time::SystemTime::now());
        self.prefs_usage = Some(self.session_usage());
        self.notice = Some(format!("Cleaned up {} old session(s), {}", done.removed, wavcraft_core::space::format_bytes(done.freed)));
        done
    }

    /// Show a folder picker for the sessions root.
    pub(in crate::app) fn pick_session_folder(&mut self) {
        let Some(path) = rfd::FileDialog::new().set_directory(&self.sessions.path).pick_folder() else { return };
        self.set_session_folder(Some(path));
    }

    /// Use `path` (the default when `None`) for the next opens, and keep it in the settings.
    pub(in crate::app) fn set_session_folder(&mut self, path: Option<PathBuf>) {
        let (path, source) = match path {
            Some(p) => (p, FolderSource::SettingsFile),
            None => (default_sessions_root(), FolderSource::Default),
        };
        if let Err(why) = settings::check_folder(&path) {
            self.error = Some(format!("The session folder {} can't be used: {why}. Still using {}.", path.display(), self.sessions.path.display()));
            self.notice = None;
            return;
        }
        let overridden = matches!(self.sessions.source, FolderSource::CommandLine | FolderSource::Environment);
        self.settings.session_folder = (source == FolderSource::SettingsFile).then(|| path.clone());
        let saved = match &self.settings_path {
            Some(file) => self.settings.save(file).map_err(|e| format!("could not save the setting to {}: {e}", file.display())),
            None => Err("this system has no settings folder, so it lasts until WavCraft closes".to_string()),
        };
        self.sessions = SessionFolder { path, source, warning: None };
        self.mtv.take_dir = self.sessions.path.join("takes");
        let mut msg = format!("Session folder: {} (from the next file opened)", self.sessions.path.display());
        match saved {
            Ok(()) if overridden => msg.push_str(". Saved, but --session-dir or WAVCRAFT_SESSION_DIR will win again at the next start"),
            Ok(()) => {}
            Err(e) => msg.push_str(&format!("; {e}")),
        }
        self.error = None;
        self.notice = Some(msg);
    }
}
