//! Frame timing, view label text, amplitude/zoom/channel setters, settings persistence, and face switching.

use crate::app::*;

impl WaveApp {
    /// Write the settings file (the message says why not, in words).
    /// Starts timing the work of one frame (called first in `logic`).
    pub(in crate::app) fn frame_timer_begin(&mut self) {
        self.frame_start = Some(Instant::now());
    }

    /// Ends the timing of one frame and keeps its work time in ms (called last in `ui`). Does
    /// nothing when no frame was started, as when the window is hidden.
    pub(in crate::app) fn frame_timer_end(&mut self) {
        let Some(start) = self.frame_start.take() else {
            return;
        };
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        if self.frame_times.len() >= FRAME_TIMES_CAP {
            self.frame_times.pop_front();
        }
        self.frame_times.push_back(ms);
    }

    /// The visible range as `<first>-<last>` frames, for NAV.
    pub(in crate::app) fn view_text(&self) -> String {
        let frames = self.doc.as_ref().map_or(0, Document::frames) as f64;
        format!("{}-{}", self.view.start.round(), self.view.end(self.editor_width).min(frames).round())
    }

    /// Use `scale` on the amplitude ruler and keep it in the settings file.
    pub(in crate::app) fn set_amp_scale(&mut self, scale: AmpScale) {
        self.settings.amp_scale = scale;
        if let Err(e) = self.save_settings() {
            log::warn!(target: "wavcraft", "could not save the ruler scale: {e}");
        }
    }

    /// Put the time the window spans now in Zoom to Time slot `slot` (0-based); returns the seconds.
    pub(in crate::app) fn set_zoom_slot(&mut self, slot: usize) -> Result<f64, String> {
        let rate = self.doc.as_ref().map_or(0, Document::sample_rate);
        if rate == 0 {
            return Err("no file is open".to_string());
        }
        // The view may show less than the window when the file is shorter than it.
        let secs = self.view.span_frames(self.editor_width.max(1.0)) / f64::from(rate);
        if !self.settings.zoom_presets.set(slot, secs) {
            return Err(format!("slot {} cannot hold {secs} s", slot + 1));
        }
        if let Err(e) = self.save_settings() {
            log::warn!(target: "wavcraft", "could not save the zoom slots: {e}");
        }
        Ok(self.settings.zoom_presets.0[slot])
    }

    /// Show the waveform's channels layered or stacked, and keep the choice in the settings file.
    pub(in crate::app) fn set_channel_layout(&mut self, layout: ChannelLayout) {
        self.settings.channel_layout = layout;
        if let Err(e) = self.save_settings() {
            log::warn!(target: "wavcraft", "could not save the channel layout: {e}");
        }
    }

    /// Persist the current settings file to disk.
    pub(in crate::app) fn save_settings(&self) -> Result<(), String> {
        match &self.settings_path {
            Some(file) => self.settings.save(file).map_err(|e| format!("could not save the settings to {}: {e}", file.display())),
            None => Err("this system has no settings folder, so the setting lasts until WavCraft closes".to_string()),
        }
    }

    /// Switch the interface's face (M1.4): the View menu's radios, the toolbar's two-way switch,
    /// the `view.face.*` action rows and the `FACE` control verb all come through here. The choice
    /// is kept in the settings file, so it survives a restart.
    pub(in crate::app) fn set_face(&mut self, face: settings::Face) -> Result<(), String> {
        self.pref_set("face", face.name())
    }
}
