//! Spectral display state, settings persistence, frequency axis accessors, and edit-to-picture timing.

use wavcraft_core::actions::ActionId;
use wavcraft_core::freq_axis::{FreqAxis, Scale};
use wavcraft_core::spectrogram::{SpectrogramParams, step_fft_size};

use super::super::WaveApp;
use super::set_axis;

/// The time from a document change to the first spectral picture of the new state (B2.5).
#[derive(Debug, Default)]
pub(in crate::app) struct EditToPicture {
    began: Option<std::time::Instant>,
    generation: Option<usize>,
    ms: Option<u64>,
}

impl EditToPicture {
    /// A document change starts the clock.
    pub(in crate::app) fn begin(&mut self) {
        *self = Self { began: Some(std::time::Instant::now()), generation: None, ms: None };
    }

    /// The changed document is ready as `generation`; a picture of that generation stops the clock.
    pub(in crate::app) fn document_ready(&mut self, generation: usize) {
        if self.began.is_some() && self.ms.is_none() {
            self.generation = Some(generation);
        }
    }

    /// A spectral picture of `generation` was drawn.
    pub(in crate::app) fn picture(&mut self, generation: usize) {
        if let Some(b) = self.began
            && self.generation == Some(generation)
            && self.ms.is_none()
        {
            self.ms = Some(u64::try_from(b.elapsed().as_millis()).unwrap_or(u64::MAX));
        }
    }

    /// `edit_to_picture_ms=<n>`, `pending` or `none`.
    pub(in crate::app) fn answer(&self) -> String {
        match (self.ms, self.began) {
            (Some(n), _) => format!("edit_to_picture_ms={n}"),
            (None, Some(_)) => "edit_to_picture_ms=pending".to_string(),
            (None, None) => "edit_to_picture_ms=none".to_string(),
        }
    }
}

impl WaveApp {
    /// The options as `STATE` reports them.
    pub(in crate::app) fn spectral_state(&self) -> String {
        format!(
            "spectral={} fft={} window={} range={} split={}",
            u8::from(self.panels.is_shown("spectral")),
            self.settings.spec_resolution,
            self.settings.spec_window.name(),
            self.settings.spec_db_range,
            self.settings.spec_split_pct
        )
    }

    /// Apply a changed resolution, window or range to the display at once, and save it.
    pub(in crate::app) fn spectral_changed(&mut self) {
        self.settings.apply_to_spectrogram(&mut self.params);
        self.spectrum = None;
        self.spectral_dirty = true;
    }

    /// Spectral resolution up (`steps` > 0: a longer FFT, finer in pitch) or down.
    pub(in crate::app) fn step_resolution(&mut self, steps: i32) {
        self.settings.spec_resolution = step_fft_size(self.settings.spec_resolution as usize, steps) as u32;
        self.spectral_changed();
    }

    /// The four scale keys (B2.3): one step more log or more linear, or fully log or fully linear.
    /// Any other id leaves the scale as it is.
    pub(in crate::app) fn step_freq_scale(&mut self, id: ActionId) {
        let current = self.freq_axis().scale();
        let scale = match id {
            ActionId::SpectralScaleMoreLog => current.more_log(),
            ActionId::SpectralScaleMoreLinear => current.more_linear(),
            ActionId::SpectralScaleFullLog => Scale::LogFull,
            ActionId::SpectralScaleFullLinear => Scale::Linear,
            _ => return,
        };
        let axis = self.freq_axis().with_scale_kind(scale, self.rate());
        self.set_freq_axis(axis);
    }

    /// Write the settings file; a failure is logged, the setting still holds for this run.
    pub(in crate::app) fn persist_settings(&mut self) {
        if let Some(file) = &self.settings_path
            && let Err(e) = self.settings.save(file)
        {
            log::warn!(target: "wavcraft", "could not save the settings to {}: {e}", file.display());
        }
    }

    /// The open file's sample rate (48 kHz with none open, only to bound the band).
    pub(in crate::app) fn rate(&self) -> u32 {
        self.doc.as_ref().map_or(48_000, |d| d.sample_rate())
    }

    /// The spectral display's band as drawn: the parameters' band made usable for the file's rate.
    pub(in crate::app) fn freq_axis(&self) -> FreqAxis {
        FreqAxis::from_params(&self.params).clamped(self.rate())
    }

    /// Show `axis` (made usable for the file's rate) in the spectral display.
    pub(super) fn set_freq_axis(&mut self, axis: FreqAxis) {
        let rate = self.rate();
        set_axis(&mut self.params, &mut self.spectrum, axis, rate);
    }

    /// Keep the band and scale in the settings once nothing is being dragged.
    pub(in crate::app) fn keep_freq_axis(&mut self, ctx: &egui::Context) {
        let shown = FreqAxis::from_params(&self.params);
        let kept = self.settings.spectral_view.unwrap_or_else(|| FreqAxis::from_params(&SpectrogramParams::default()));
        if shown != kept && self.freq_drag.is_none() && !ctx.input(|i| i.pointer.any_down()) {
            self.settings.spectral_view = Some(shown);
            self.persist_settings();
        }
    }

    /// `freqband=<lo>-<hi>:<lin|log_partial|log>`: the band as drawn.
    pub(in crate::app) fn freq_band_state(&self) -> String {
        let a = self.freq_axis();
        format!("freqband={}-{}:{}", a.min_hz, a.max_hz, a.scale().word())
    }

    /// `statusbar=<fields shown>`.
    pub(in crate::app) fn status_state(&self) -> String {
        format!("statusbar={}", self.settings.status_fields.to_list())
    }

    /// Write the divider, the display options and the panels' state to the settings file.
    pub(in crate::app) fn save_spectral_now(&mut self) {
        self.spectral_dirty = false;
        self.save_panels();
    }
}
