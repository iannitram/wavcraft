//! HUD, level meter, input monitor sync, and input strip controls.

use crate::app::*;

impl WaveApp {
    /// View > Show HUD, and the HUD's own Hide: show or hide the amplitude HUD, and remember it.
    pub(in crate::app) fn set_show_hud(&mut self, on: bool) {
        self.settings.show_hud = on;
        self.persist_settings();
    }

    /// Show or hide the Levels strip, and keep the choice in the settings file.
    pub(in crate::app) fn set_show_levels(&mut self, on: bool) {
        self.settings.show_levels = on;
        self.meters.show_levels = on;
        self.persist_settings();
    }

    /// Turn the input meter on or off (opening or closing the input stream with it).
    pub(in crate::app) fn set_meter_input(&mut self, on: bool) {
        self.meter_input = on;
        self.sync_input();
    }

    /// Keep the input stream open exactly while the meter is on or a mic check listens, and on
    /// the device the preferences name.
    pub(in crate::app) fn sync_input(&mut self) {
        let want = self.meter_input || self.mic.is_some();
        let device = self.settings.input_device.clone();
        if self.input.is_open() && (!want || self.input.stale(device.as_deref())) {
            self.input.stop();
        }
        if want && !self.input.is_open() && self.input.error.is_none() {
            self.input.start(device.as_deref());
        }
        if !want {
            self.input.error = None;
        }
        self.meters.input_view = bars_source(self.rec.meter().map(|(p, _)| p), self.input.is_open(), self.player.is_playing(), [0.0; 2], [0.0; 2]).1;
    }

    /// The peaks and energy for this frame's bars: the take's while recording, else the input's
    /// while it is open and nothing plays, else the player's.
    pub(in crate::app) fn meter_peaks(&self) -> ([f32; 2], [(f32, u64); 2]) {
        let out = self.player.take_levels();
        let energy = self.player.take_energy();
        let inp = if self.input.is_open() { self.input.tap.take_peaks() } else { [0.0, 0.0] };
        let (peaks, source_is_take) = bars_source(self.rec.meter().map(|(p, _)| p), self.input.is_open(), self.player.is_playing(), inp, out);
        let energy = if source_is_take { [(0.0, 0), (0.0, 0)] } else { energy };
        (peaks, energy)
    }

    /// The row above the bars: what they show, and the input switch.
    pub(in crate::app) fn input_strip(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let mut on = self.meter_input;
            if ui.toggle_value(&mut on, "Input").on_hover_text("Meter the input device while nothing plays (nothing is recorded)").changed() {
                self.set_meter_input(on);
            }
            let text = if let Some(e) = self.input.error.clone() {
                format!("Input unavailable: {e}")
            } else if self.rec.is_active() {
                "Recording: the bars show the take".to_string()
            } else if self.meters.input_view {
                format!("Monitoring {} (armed, not recording)", self.input.source)
            } else if self.input.is_open() {
                "Input armed: the bars show playback".to_string()
            } else {
                "Output".to_string()
            };
            ui.weak(text);
            if ui.small_button("Mic Check…").clicked() {
                self.mic_dialog.get_or_insert(MicDialog { secs: 5.0, result: None });
            }
        });
    }
}
