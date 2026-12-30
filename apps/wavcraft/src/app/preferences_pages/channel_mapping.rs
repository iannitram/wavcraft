//! Audio Channel Mapping preferences page.

use crate::app::*;

impl WaveApp {
    /// Draw the Audio Channel Mapping preferences page.
    pub(in crate::app) fn pref_page_channel_mapping(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        let doc_channels = self.doc.as_ref().map_or(2, |d| d.state.channel_count()).max(1);
        let out_channels = self.player.out_channels.max(2);
        let names = ["[L]", "[R]", "[C]", "[LFE]", "[Ls]", "[Rs]"];
        let tag = |c: usize| names.get(c).map_or(String::new(), |n| format!(" {n}"));
        pref_group(ui, "Default Stereo Input", |ui| {
            ui.label(format!("Device: {}", self.settings.input_device.clone().unwrap_or_else(|| settings::SYSTEM_DEFAULT.to_string())));
            egui::Grid::new("pref-in-map").num_columns(2).striped(true).show(ui, |ui| {
                ui.strong("Device Channels");
                ui.strong("File Channels");
                ui.end_row();
                for i in 0..2usize {
                    let now = self.settings.input_map.get(i);
                    ui.label(format!("Input {}", i + 1));
                    let shown = now.map_or("Automatic".to_string(), |t| format!("{}{}", t + 1, tag(t)));
                    egui::ComboBox::from_id_salt(("in_map", i)).selected_text(shown).show_ui(ui, |ui| {
                        if ui.selectable_label(now.is_none(), "Automatic").clicked() {
                            *action = Some(PrefAction::Set("input_map", map_text_with(&self.settings.input_map, i, None, 0)));
                        }
                        for t in 0..2usize {
                            if ui.selectable_label(now == Some(t), format!("{}{}", t + 1, tag(t))).clicked() {
                                *action = Some(PrefAction::Set("input_map", map_text_with(&self.settings.input_map, i, Some(t), 0)));
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
        pref_group(ui, "Output", |ui| {
            ui.label(format!("Device: {}", self.player.device));
            egui::Grid::new("pref-out-map").num_columns(2).striped(true).show(ui, |ui| {
                ui.strong("File Channels");
                ui.strong("Device Channels");
                ui.end_row();
                for c in 0..doc_channels {
                    let now = self.settings.output_map.get(c);
                    ui.label(format!("{}{}", c + 1, tag(c)));
                    let shown = match (now, self.settings.output_map.is_default()) {
                        (Some(t), _) => format!("{} {}", self.player.device, t + 1),
                        (None, true) => "Automatic".to_string(),
                        (None, false) => "(Unavailable)".to_string(),
                    };
                    egui::ComboBox::from_id_salt(("out_map", c)).selected_text(shown).show_ui(ui, |ui| {
                        if ui.selectable_label(now.is_none(), "(Unavailable)").clicked() {
                            *action = Some(PrefAction::Set("output_map", map_text_with(&self.settings.output_map, c, None, doc_channels)));
                        }
                        for t in 0..out_channels {
                            if ui.selectable_label(now == Some(t), format!("{} {}", self.player.device, t + 1)).clicked() {
                                *action = Some(PrefAction::Set("output_map", map_text_with(&self.settings.output_map, c, Some(t), doc_channels)));
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
        if ui.button("Back to automatic").clicked() {
            *action = Some(PrefAction::ClearMaps);
        }
    }
}
