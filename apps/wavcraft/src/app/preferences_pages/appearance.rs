//! Appearance preferences page: presets bar and General tab.

use crate::app::*;

impl WaveApp {
    /// Draw the Appearance preferences page.
    pub(in crate::app) fn pref_page_appearance(&mut self, ui: &mut egui::Ui, m: &theme::Metrics, action: &mut Option<PrefAction>) {
        ui.horizontal(|ui| {
            ui.label("Presets:");
            let names = self.settings.preset_names();
            egui::ComboBox::from_id_salt("pref-look-presets").selected_text("(Default)").show_ui(ui, |ui| {
                for name in &names {
                    if ui.selectable_label(false, name).clicked() {
                        *action = Some(PrefAction::Preset("load", name.clone()));
                    }
                }
            });
            ui.add(egui::TextEdit::singleline(&mut self.preset_name).hint_text("preset name").desired_width(m.text_field_medium_width));
            if ui.button("Save").clicked() {
                *action = Some(PrefAction::Preset("save", self.preset_name.clone()));
            }
            if ui.add_enabled(names.contains(&self.preset_name), egui::Button::new("Delete")).clicked() {
                *action = Some(PrefAction::Preset("delete", self.preset_name.clone()));
            }
        });
        let tab_id = ui.id().with("pref-look-tab");
        let mut general = ui.data(|d| d.get_temp::<bool>(tab_id)).unwrap_or(false);
        ui.horizontal(|ui| {
            if ui.selectable_label(!general, "Editor Panel").clicked() {
                general = false;
            }
            if ui.selectable_label(general, "General").clicked() {
                general = true;
            }
        });
        ui.data_mut(|d| d.insert_temp(tab_id, general));
        if general {
            self.pref_page_appearance_general(ui, action);
        } else {
            self.pref_page_appearance_colors(ui, m, action);
        }
    }

    /// Draw the General tab of the Appearance preferences page.
    pub(in crate::app) fn pref_page_appearance_general(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        pref_group(ui, "Brightness", |ui| {
            pref_number(
                ui,
                "Darker … Lighter:",
                "ui_brightness",
                self.settings.ui_brightness,
                settings::MIN_BRIGHTNESS..=settings::MAX_BRIGHTNESS,
                "x",
                action,
            );
            if ui.button("Default").clicked() {
                *action = Some(PrefAction::Set("ui_brightness", settings::DEFAULT_BRIGHTNESS.to_string()));
            }
        });
        pref_group(ui, "Highlight Color", |ui| {
            pref_choice(
                ui,
                "Interactive Controls:",
                "ui_accent",
                self.settings.ui_accent.name(),
                settings::UiAccent::ALL.iter().map(|c| c.name()),
                action,
            );
        });
        pref_group(ui, "WavCraft", |ui| {
            pref_choice(ui, "Theme:", "theme", self.settings.theme.name(), settings::Theme::ALL.iter().map(|c| c.name()), action);
            pref_check(ui, "Large controls (44 px touch targets)", "large_controls", self.settings.large_controls, action);
            pref_choice(
                ui,
                "Window layout:",
                "layout_style",
                self.settings.layout_style.name(),
                settings::LayoutStyle::ALL.iter().map(|c| c.name()),
                action,
            );
            pref_choice(
                ui,
                "Startup view:",
                "startup_view",
                self.settings.startup_view.name(),
                settings::StartupView::ALL.iter().map(|c| c.name()),
                action,
            );
            pref_number(ui, "Contrast:", "ui_contrast", self.settings.ui_contrast, settings::MIN_CONTRAST..=settings::MAX_CONTRAST, "x", action);
            pref_choice(
                ui,
                "Spectrogram palette:",
                "spec_palette",
                self.settings.spec_palette.name(),
                settings::SpecPalette::ALL.iter().map(|c| c.name()),
                action,
            );
            ui.horizontal_wrapped(|ui| {
                ui.label("Quick look:");
                for (label, t, lay, acc, sp) in [
                    (
                        "Charcoal Green",
                        settings::Theme::Charcoal,
                        settings::LayoutStyle::Workbench,
                        settings::UiAccent::Green,
                        settings::SpecPalette::Forest,
                    ),
                    (
                        "Charcoal Blue",
                        settings::Theme::Charcoal,
                        settings::LayoutStyle::Workbench,
                        settings::UiAccent::Blue,
                        settings::SpecPalette::Ember,
                    ),
                    (
                        "Classic Retro",
                        settings::Theme::Classic,
                        settings::LayoutStyle::Workbench,
                        settings::UiAccent::Green,
                        settings::SpecPalette::Forest,
                    ),
                    ("Default Dark", settings::Theme::Dark, settings::LayoutStyle::Standard, settings::UiAccent::Blue, settings::SpecPalette::Ember),
                    (
                        "Default Light",
                        settings::Theme::Light,
                        settings::LayoutStyle::Standard,
                        settings::UiAccent::Blue,
                        settings::SpecPalette::Ember,
                    ),
                ] {
                    let on = self.settings.theme == t
                        && self.settings.layout_style == lay
                        && self.settings.ui_accent == acc
                        && self.settings.colors == appearance::Colors::default();
                    if ui.selectable_label(on, label).clicked() {
                        *action = Some(PrefAction::LookPreset(t, lay, acc, sp));
                    }
                }
            });
        });
    }
}
