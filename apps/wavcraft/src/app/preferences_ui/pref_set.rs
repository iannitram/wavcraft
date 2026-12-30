//! Preference action dispatch, presets, and audio setup profiles.

use crate::app::*;

impl WaveApp {
    /// Set preference `key` (the dialog's and `PREF set`'s one way in): check the value, carry
    /// it out (reopen the output, change the crossfades, use the folder) and save the file.
    pub(in crate::app) fn pref_set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let mut next = self.settings.clone();
        next.set(key, value)?;
        if key == "session_folder" {
            let path = next.session_folder.clone();
            if let Some(p) = &path {
                settings::check_folder(p).map_err(|why| format!("the session folder {} can't be used: {why}", p.display()))?;
            }
            self.set_session_folder(path);
            return Ok(());
        }
        self.settings = next;
        if HW_KEYS.contains(&key) {
            self.remember_hardware();
        }
        match key {
            "crossfade_cut_join_ms" | "crossfade_edge_ms" => self.apply_crossfades(),
            "output_device" | "buffer_frames" => {
                self.player.set_output(output_choice(&self.settings));
                self.restart_effect_preview_if_rate_changed();
            }
            "audio_host" => {
                // The devices belong to the host: ask again, and reopen on it.
                self.player.set_output(output_choice(&self.settings));
                self.restart_effect_preview_if_rate_changed();
                self.devices_rx = Some(crate::player::list_devices_in_background(self.settings.audio_host.clone()));
            }
            // sync_input reopens the monitor on the new device on the next frame.
            "input_device" => {}
            "output_map" => self.player.set_map(self.settings.output_map.clone()),
            "playback_quality" => self.player.set_quality(self.settings.playback_quality),
            "spec_resolution" | "spec_db_range" | "spec_window" => {
                self.settings.apply_to_spectrogram(&mut self.params);
                self.spectrum = None;
            }
            "time_display" => self.time_format = self.settings.time_display,
            "face" => self.face = self.settings.face,
            "cache_mb" => self.block_cache.set_budget(self.settings.cache_bytes()),
            // A new custom rate moves a live custom display with it (the setting itself is already stored).
            "custom_fps" => {
                if matches!(self.time_format, TimeFormat::Custom(_)) {
                    self.time_format = TimeFormat::Custom(self.settings.custom_fps);
                    self.panel_edit = None;
                }
            }
            _ => {}
        }
        self.save_settings()
    }

    /// `APPEARANCE preset save|load|delete <name>` and the page's buttons: change the presets
    /// (and, for load, the live appearance, which `apply_look` picks up) and save the file.
    pub(in crate::app) fn preset_do(&mut self, verb: &str, name: &str) -> Result<(), String> {
        match verb {
            "save" => self.settings.save_preset(name)?,
            "load" => self.settings.load_preset(name)?,
            "delete" => self.settings.delete_preset(name)?,
            _ => return Err("APPEARANCE preset save|load|delete <name>".to_string()),
        }
        self.save_settings()
    }

    /// Keep the hardware settings as the active device setup's profile.
    pub(in crate::app) fn remember_hardware(&mut self) {
        self.profiles.remember(&Hardware::of(&self.settings));
        self.save_profiles();
    }

    /// Persist the current audio profile store to disk.
    pub(in crate::app) fn save_profiles(&self) {
        if let Some(p) = &self.profiles_path
            && let Err(e) = self.profiles.save(p)
        {
            log::warn!("could not save the audio profiles to {}: {e}", p.display());
        }
    }

    /// The device setup is now `outputs`/`inputs`: restore that setup's hardware settings (a
    /// stored device that is not on offer falls back to the system default) and reopen the output.
    pub(in crate::app) fn activate_setup(&mut self, outputs: &[String], inputs: &[String]) -> Outcome {
        let (outcome, hw) = self.profiles.activate(outputs, inputs, &Hardware::of(&self.settings));
        if outcome != Outcome::Unchanged {
            hw.apply(&mut self.settings);
            self.player.set_output(output_choice(&self.settings));
            self.restart_effect_preview_if_rate_changed();
            self.player.set_map(self.settings.output_map.clone());
            if let Err(e) = self.save_settings() {
                log::warn!("{e}");
            }
        }
        self.save_profiles();
        outcome
    }
}
