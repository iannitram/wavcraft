//! Metadata panel body orchestration and filter/display-set controls.

use crate::app::*;

impl WaveApp {
    /// Helper method `metadata_panel_body` on `WaveApp`.
    pub(in crate::app) fn metadata_panel_body(&mut self, ui: &mut egui::Ui) {
        ui.heading("Metadata");
        let Some(editor) = self.editor.as_ref() else {
            ui.label("No file open.");
            return;
        };
        let src = editor.history.current().source().clone();
        // The file fields, the XMP fields (f62), then the channel names.
        let mut keys = src.meta.keys();
        let at = keys.iter().position(|k| k.starts_with("chname.")).unwrap_or(keys.len());
        keys.splice(at..at, wavcraft_core::xmp::FIELDS.iter().map(|f| f.name.to_string()));
        if self.meta_for.as_ref().is_none_or(|a| !Arc::ptr_eq(a, &src)) || self.meta_draft.len() != keys.len() {
            self.meta_draft = keys.iter().map(|f| src.meta.get(f).unwrap_or_default()).collect();
            self.meta_for = Some(src.clone());
        }
        self.metadata_panel_controls(ui, &src);
        let needle = self.meta_filter.trim().to_lowercase();
        let visible: Vec<bool> = {
            let rows = wavcraft_core::meta_view::rows(&src.meta);
            keys.iter()
                .zip(self.meta_draft.iter())
                .map(|(f, draft)| {
                    let label = rows.iter().find(|r| r.key == *f).map(|r| r.label.to_lowercase()).unwrap_or_default();
                    // Channel names are not in the display sets: they always show.
                    (f.starts_with("chname.") || self.meta_sets.is_shown(f))
                        && (needle.is_empty()
                            || f.to_lowercase().contains(&needle)
                            || label.contains(&needle)
                            || draft.to_lowercase().contains(&needle))
                })
                .collect()
        };
        // Apply keeps its own row under the scrolling fields, so it is always in sight.
        let changed = keys.iter().zip(self.meta_draft.iter()).any(|(f, draft)| *draft != src.meta.get(f).unwrap_or_default());
        let apply_row = 2.0 * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y);
        let fields_height = (ui.available_height() - apply_row).max(ui.spacing().interact_size.y);
        let rows = wavcraft_core::meta_view::rows(&src.meta);
        let apply = self.metadata_panel_scroll(ui, &src, &keys, &visible, &rows, &needle, fields_height, changed);
        if apply {
            let changes: Vec<(String, String)> = keys.iter().cloned().zip(self.meta_draft.iter().cloned()).collect();
            match self.apply_metadata(&changes) {
                Ok(_) => self.meta_for = None,
                Err(e) => self.error = Some(format!("Metadata: {e}")),
            }
        }
    }

    /// Renders the filter input, display-set selector, and field-visibility checkboxes.
    pub(in crate::app) fn metadata_panel_controls(&mut self, ui: &mut egui::Ui, src: &Arc<wavcraft_core::doc::SourceFormat>) {
        // f98: a filter, and display sets (which fields the panel shows).
        let mut sets_changed = false;
        ui.horizontal(|ui| {
            ui.label("Filter");
            ui.add(egui::TextEdit::singleline(&mut self.meta_filter).hint_text("name or value").desired_width(f32::INFINITY));
        });
        let all_keys = Self::all_meta_keys();
        ui.horizontal(|ui| {
            let shown = self.meta_sets.active.clone().unwrap_or_else(|| "All fields".to_string());
            egui::ComboBox::from_id_salt("metaset").selected_text(shown).show_ui(ui, |ui| {
                if ui.selectable_label(false, "All fields").clicked() {
                    self.meta_sets.show_only(None);
                    sets_changed = true;
                }
                for name in self.meta_sets.sets.keys().cloned().collect::<Vec<_>>() {
                    if ui.selectable_label(false, &name).clicked() {
                        let _ = self.meta_sets.load(&name);
                        sets_changed = true;
                    }
                }
            });
            ui.add(egui::TextEdit::singleline(&mut self.meta_set_name).hint_text("set name").desired_width(theme::metrics().text_field_narrow_width));
            if ui.button("Save").clicked() && self.meta_sets.save(&self.meta_set_name, &all_keys).is_ok() {
                sets_changed = true;
            }
            if ui.button("Delete").clicked() && self.meta_sets.delete(&self.meta_set_name).is_ok() {
                sets_changed = true;
            }
        });
        ui.collapsing("Fields shown", |ui| {
            let rows = wavcraft_core::meta_view::rows(&src.meta);
            for key in &all_keys {
                let mut on = self.meta_sets.is_shown(key);
                if ui.checkbox(&mut on, meta_labels::label(&rows, key)).changed() {
                    let mut now: Vec<String> = all_keys.iter().filter(|k| self.meta_sets.is_shown(k)).cloned().collect();
                    now.retain(|k| k != key);
                    if on {
                        now.push(key.clone());
                    }
                    self.meta_sets.show_only(Some(now));
                    sets_changed = true;
                }
            }
        });
        if sets_changed {
            self.save_meta_sets();
        }
    }
}
