//! Audio Hardware preferences page.

use crate::app::*;

impl WaveApp {
    /// Draw the Audio Hardware preferences page.
    pub(in crate::app) fn pref_page_audio_hardware(&mut self, ui: &mut egui::Ui, m: &theme::Metrics, action: &mut Option<PrefAction>) {
        let hosts = crate::player::host_names();
        let host_now = self.settings.audio_host.clone();
        egui::Grid::new("pref-hw").num_columns(2).spacing([m.space_m, m.space_s]).show(ui, |ui| {
            ui.label("Device Class:");
            let shown = if host_now.is_none() { format!("{} (default)", self.player.host) } else { self.player.host.clone() };
            egui::ComboBox::from_id_salt("audio_host").width(m.preferences_field_width).selected_text(shown).show_ui(ui, |ui| {
                if ui.selectable_label(host_now.is_none(), settings::SYSTEM_DEFAULT).clicked() {
                    *action = Some(PrefAction::Set("audio_host", String::new()));
                }
                for name in &hosts {
                    if ui.selectable_label(host_now.as_ref() == Some(name), name).clicked() {
                        *action = Some(PrefAction::Set("audio_host", name.clone()));
                    }
                }
            });
            ui.end_row();
            for (label, key, list, now) in [
                ("Default Input:", "input_device", &self.devices.input, &self.settings.input_device),
                ("Default Output:", "output_device", &self.devices.output, &self.settings.output_device),
            ] {
                let shown = now.clone().unwrap_or_else(|| settings::SYSTEM_DEFAULT.to_string());
                let gone = now.as_ref().is_some_and(|n| !list.contains(n));
                ui.label(label);
                egui::ComboBox::from_id_salt(key)
                    .width(m.preferences_field_width)
                    .selected_text(if gone { format!("{shown} (not connected)") } else { shown.clone() })
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(now.is_none(), settings::SYSTEM_DEFAULT).clicked() {
                            *action = Some(PrefAction::Set(key, String::new()));
                        }
                        for name in list.iter() {
                            if ui.selectable_label(now.as_ref() == Some(name), name).clicked() {
                                *action = Some(PrefAction::Set(key, name.clone()));
                            }
                        }
                    });
                ui.end_row();
            }
            ui.label("Latency:");
            let shown = self.settings.buffer_frames.map_or(settings::DEVICE_DEFAULT.to_string(), |n| format!("{n} frames"));
            egui::ComboBox::from_id_salt("buffer_frames").width(m.preferences_field_width).selected_text(shown).show_ui(ui, |ui| {
                if ui.selectable_label(self.settings.buffer_frames.is_none(), settings::DEVICE_DEFAULT).clicked() {
                    *action = Some(PrefAction::Set("buffer_frames", String::new()));
                }
                for n in self.player.buffer_range.map(wavcraft_core::chanmap::buffer_choices).unwrap_or_default() {
                    if ui.selectable_label(self.settings.buffer_frames == Some(n), format!("{n} frames")).clicked() {
                        *action = Some(PrefAction::Set("buffer_frames", n.to_string()));
                    }
                }
            });
            ui.end_row();
        });
        ui.horizontal(|ui| {
            if ui.button("Refresh").on_hover_text("Look for devices again").clicked() {
                *action = Some(PrefAction::RefreshDevices);
            }
            if self.devices_rx.is_some() {
                ui.spinner();
                ui.label("Looking for devices…");
            }
        });
        match &self.player.error {
            Some(e) => ui.colored_label(theme::pal().cursor, format!("No sound: {e}")),
            None => ui.weak(format!(
                "Playing on {} ({}, {} channels, buffer {}).",
                self.player.device,
                self.player.host,
                self.player.out_channels,
                self.player.buffer.map_or("device default".to_string(), |n| format!("{n} frames"))
            )),
        };
    }
}
