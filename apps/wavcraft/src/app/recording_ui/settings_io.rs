//! Config directory resolution, noise print I/O, and settings bundle import/export/reload.

use crate::app::*;

impl WaveApp {
    /// The folder the settings files live in.
    pub(in crate::app) fn config_dir(&self) -> Result<&Path, String> {
        self.settings_path.as_deref().and_then(Path::parent).ok_or_else(|| "this system has no settings folder".to_string())
    }

    /// The one-line description of a noise print, shared by the bare `NOISE_PRINT` verb and the
    /// save and load replies.
    pub(in crate::app) fn noise_print_summary(p: &wavcraft_core::noise::NoisePrint) -> String {
        format!("frames={} channels={} rate={}", p.frames, p.density.len(), p.sample_rate)
    }

    /// Effects › Save Noise Print: write the current print to `path`.
    pub(in crate::app) fn save_noise_print(&self, path: &Path) -> Result<String, String> {
        let Some(p) = wavcraft_core::noise::current() else {
            return Err("There is no noise print to save: capture one first".to_string());
        };
        p.save(path)?;
        Ok(Self::noise_print_summary(&p))
    }

    /// Effects › Load Noise Print: read a print from `path` and make it the current one.
    pub(in crate::app) fn load_noise_print(&self, path: &Path) -> Result<String, String> {
        let p = wavcraft_core::noise::NoisePrint::load(path)?;
        let summary = Self::noise_print_summary(&p);
        wavcraft_core::noise::set_current(p);
        Ok(summary)
    }

    /// File › Export Application Settings: the settings, shortcut overrides and workspaces in
    /// one file at `path`.
    pub(in crate::app) fn export_settings(&mut self, path: &Path) -> Result<String, String> {
        let dir = self.config_dir()?.to_path_buf();
        bundle::export(&dir, path).map_err(|e| format!("could not export the settings to {}: {e}", path.display()))?;
        let msg = format!("Settings exported to {}", path.display());
        self.error = None;
        self.notice = Some(msg.clone());
        Ok(msg)
    }

    /// File › Import Application Settings: check the file at `path` whole, then replace the
    /// settings with it (the old files stay beside the new as `.old`).
    pub(in crate::app) fn import_settings(&mut self, path: &Path) -> Result<String, String> {
        let dir = self.config_dir()?.to_path_buf();
        match bundle::import(&dir, path) {
            Ok(names) => {
                self.reload_settings();
                let msg = format!("Settings imported from {} ({}); the old ones are kept as .old files", path.display(), names.join(", "));
                self.error = None;
                self.notice = Some(msg.clone());
                Ok(msg)
            }
            Err(e) => {
                let why = format!("Settings not imported, nothing was changed: {e}");
                self.error = Some(why.clone());
                Err(why)
            }
        }
    }

    /// Read the settings file again and apply the session folder from the next open (the
    /// command-line flag and the environment variable still win, as at start).
    pub(in crate::app) fn reload_settings(&mut self) {
        self.settings = self.settings_path.as_deref().map(Settings::load).unwrap_or_default();
        // Everything `WaveApp::new` derives from the settings, applied now rather than at the next start.
        self.panels = PanelSet::from_hidden(&self.settings.hidden_panels);
        self.time_format = self.settings.time_display;
        self.apply_crossfades();
        self.apply_snap();
        self.player.set_output(output_choice(&self.settings));
        self.restart_effect_preview_if_rate_changed();
        self.player.set_map(self.settings.output_map.clone());
        self.player.set_quality(self.settings.playback_quality);
        self.settings.apply_to_spectrogram(&mut self.params);
        self.spectrum = None;
        self.block_cache.set_budget(self.settings.cache_bytes());
        if matches!(self.sessions.source, FolderSource::CommandLine | FolderSource::Environment) {
            return;
        }
        self.sessions = settings::resolve_session_folder(None, None, &self.settings, default_sessions_root(), settings::check_folder);
        self.mtv.take_dir = self.sessions.path.join("takes");
        if let Some(w) = self.sessions.warning.clone() {
            self.error = Some(w);
        }
    }
}
