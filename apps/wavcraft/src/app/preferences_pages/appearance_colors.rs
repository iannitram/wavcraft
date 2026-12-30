//! Appearance preferences page: Editor Panel colour customisation tab.

use crate::app::*;

impl WaveApp {
    /// Draw the Editor Panel colour customisation tab of the Appearance preferences page.
    pub(in crate::app) fn pref_page_appearance_colors(&mut self, ui: &mut egui::Ui, m: &theme::Metrics, action: &mut Option<PrefAction>) {
        pref_group(ui, "Colors", |ui| {
            pref_choice(
                ui,
                "Waveform color set:",
                "waveform_colour",
                self.settings.waveform_colour.name(),
                settings::WaveColour::ALL.iter().map(|c| c.name()),
                action,
            );
            egui::Grid::new("pref-colours").num_columns(3).spacing([m.space_m, m.space_s]).show(ui, |ui| {
                for (item, title) in [
                    ("waveform", "Waveform Foreground:"),
                    ("background", "Waveform Background:"),
                    ("selection", "Waveform Selection:"),
                    ("playhead", "Playhead:"),
                    ("cursor", "Cursor:"),
                ] {
                    let Some(key) = appearance::ITEMS.iter().position(|i| *i == item).and_then(|i| COLOR_KEYS.get(i)) else { continue };
                    let now = self.settings.colors.get(item).flatten();
                    let mut rgb = now.unwrap_or_else(|| default_rgb(item, &self.settings));
                    ui.label(title);
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        *action = Some(PrefAction::Set(key, appearance::format_hex(rgb)));
                    }
                    if now.is_some() && ui.small_button("Default").clicked() {
                        *action = Some(PrefAction::Set(key, "default".to_string()));
                    }
                    ui.end_row();
                }
            });
        });
    }
}
