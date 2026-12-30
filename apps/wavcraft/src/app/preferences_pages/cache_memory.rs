//! Media & Disk Cache, Memory, and Markers & Metadata preferences pages.

use crate::app::*;

impl WaveApp {
    /// Draw the Media & Disk Cache preferences page.
    pub(in crate::app) fn pref_page_media_cache(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        pref_group(ui, "WavCraft Audio Disk Cache", |ui| {
            ui.horizontal(|ui| {
                ui.label("Primary Temp:");
                path_label(ui, &self.sessions.path);
            });
            ui.weak(format!("({})", self.sessions.source.describe()));
            ui.horizontal(|ui| {
                if ui.button("Browse...").clicked() {
                    *action = Some(PrefAction::ChooseSessionFolder);
                }
                if ui.button("Default").clicked() {
                    *action = Some(PrefAction::Set("session_folder", String::new()));
                }
            });
        });
        if let Some(u) = &self.prefs_usage {
            pref_group(ui, "Cached Sessions", |ui| {
                let n = u.sessions.to_string();
                ui.label(format!(
                    "{} using {}. {} can be recovered (never removed here); {} old enough to clean up ({}).",
                    tr_args(if u.sessions == 1 { "cache.sessions_one" } else { "cache.sessions" }, &[&n]),
                    wavcraft_core::space::format_bytes(u.bytes),
                    u.recoverable,
                    u.removable,
                    wavcraft_core::space::format_bytes(u.removable_bytes)
                ));
                ui.horizontal(|ui| {
                    if self.prefs_confirm_cleanup {
                        ui.label(format!("Delete {} session(s) of closed runs, idle {}+ days?", u.removable, self.settings.autosave_keep_days));
                        if ui.button("Delete").clicked() {
                            *action = Some(PrefAction::CleanUp(self.settings.autosave_keep_days));
                        }
                        if ui.button("Cancel").clicked() {
                            *action = Some(PrefAction::CancelCleanup);
                        }
                    } else {
                        if ui.add_enabled(u.removable > 0, egui::Button::new("Clean Up Old Sessions…")).clicked() {
                            *action = Some(PrefAction::AskCleanup);
                        }
                        if ui.button("Refresh").clicked() {
                            *action = Some(PrefAction::RefreshUsage);
                        }
                    }
                });
            });
        }
    }

    /// Draw the Memory (block cache RAM) preferences page.
    pub(in crate::app) fn pref_page_memory(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        if let Some(bytes) = wavcraft_core::store::physical_memory() {
            ui.label(format!("Installed RAM: {}", wavcraft_core::space::format_bytes(bytes)));
        }
        let mut custom = self.settings.cache_mb.is_some();
        let current = self.settings.cache_mb.unwrap_or(self.settings.cache_bytes() >> 20);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut custom, "RAM reserved for the block cache:").changed() {
                let value = if custom { current.to_string() } else { "default".to_string() };
                *action = Some(PrefAction::Set("cache_mb", value));
            }
            if custom {
                let mut mb = current;
                if ui.add(egui::DragValue::new(&mut mb).range(settings::CACHE_MB_RANGE).suffix(" MB")).changed() {
                    *action = Some(PrefAction::Set("cache_mb", mb.to_string()));
                }
            } else {
                ui.label(format!("{current} MB (default)"));
            }
        });
        ui.weak("A new size applies from the next file opened.");
    }

    /// Draw the Markers & Metadata preferences page.
    pub(in crate::app) fn pref_page_markers_metadata(&mut self, ui: &mut egui::Ui, m: &theme::Metrics, action: &mut Option<PrefAction>) {
        let mut v = self.settings.save_include_metadata;
        if ui.checkbox(&mut v, "Include markers and metadata by default on Save As / Export").changed() {
            *action = Some(PrefAction::Set("save_include_metadata", v.to_string()));
        }
        ui.horizontal(|ui| {
            ui.label("Default Name For New Cue Markers:");
            let id = ui.id().with("marker_pattern");
            let mut text = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| self.settings.marker_name_pattern.clone());
            let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(m.text_field_medium_width));
            if r.lost_focus() {
                *action = Some(PrefAction::Set("marker_name_pattern", text.clone()));
                ui.data_mut(|d| d.remove::<String>(id));
            } else {
                ui.data_mut(|d| d.insert_temp(id, text));
            }
            if self.settings.marker_name_pattern != settings::DEFAULT_MARKER_PATTERN && ui.small_button("Default").clicked() {
                *action = Some(PrefAction::Set("marker_name_pattern", settings::DEFAULT_MARKER_PATTERN.to_string()));
                ui.data_mut(|d| d.remove::<String>(id));
            }
        });
        ui.weak(format!("{{n}} is the marker's number. Next marker: {}", self.settings.marker_name(1)));
    }
}
