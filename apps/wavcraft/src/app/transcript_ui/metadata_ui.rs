//! Metadata application, display-set persistence, and metadata set commands.

use crate::app::*;

impl WaveApp {
    /// Set metadata fields as ONE undoable step ("Edit Metadata"). Nothing changes (and no step
    /// is made) when every value is already what the file has.
    pub(in crate::app) fn apply_metadata(&mut self, changes: &[(String, String)]) -> Result<bool, String> {
        if self.saving.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if self.running.is_some() {
            return Err("wait for the background job to finish, or cancel it".to_string());
        }
        let Some(editor) = self.editor.as_mut() else { return Err("no file is open".to_string()) };
        let current = editor.history.current().clone();
        let mut meta = current.source().meta.clone();
        for (field, value) in changes {
            if meta.get(field).as_deref() != Some(value.as_str()) {
                meta.set(field, value)?;
            }
        }
        if meta == current.source().meta {
            return Ok(false);
        }
        editor.history.push_metadata("Edit Metadata", current.with_metadata(meta));
        self.error = None;
        Ok(true)
    }

    /// Window › Metadata: the Broadcast Wave fields and the INFO title, artist and comment of the
    /// current step. Apply makes one history step.
    pub(in crate::app) fn metadata_panel(&mut self, ui: &mut egui::Ui) {
        self.metadata_panel_body(ui);
    }

    /// Helper method `save_meta_sets` on `WaveApp`.
    pub(in crate::app) fn save_meta_sets(&self) {
        if let Some(p) = wavcraft_core::meta_view::DisplaySets::default_path()
            && let Err(e) = self.meta_sets.save_file(&p)
        {
            log::warn!(target: "wavcraft", "could not save the metadata sets: {e}");
        }
    }

    /// Helper method `all_meta_keys` on `WaveApp`.
    pub(in crate::app) fn all_meta_keys() -> Vec<String> {
        meta::Metadata::panel_fields().iter().map(|f| f.to_string()).collect()
    }

    /// `METASET save|load|delete <name>`, `METASET fields <key,key|all>`, `METASET list` (f98).
    pub(in crate::app) fn metaset_command(&mut self, rest: &str) -> String {
        let (verb, name) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
        let r = match verb {
            "save" => self.meta_sets.save(name, &Self::all_meta_keys()),
            "load" => self.meta_sets.load(name),
            "delete" => self.meta_sets.delete(name),
            "fields" => {
                let valid = Self::all_meta_keys();
                let keys: Vec<String> = name.split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect();
                match keys.iter().find(|k| name.trim() != "all" && !valid.contains(k)) {
                    Some(bad) => Err(format!("no panel field {bad:?}")),
                    None => {
                        self.meta_sets.show_only(if name.trim() == "all" { None } else { Some(keys) });
                        Ok(())
                    }
                }
            }
            "list" => {
                let names: Vec<_> = self.meta_sets.sets.keys().map(|n| n.replace(' ', "_")).collect();
                let shown = self.meta_sets.shown.as_ref().map_or_else(|| "all".to_string(), |s| s.join(","));
                return format!(
                    "OK sets={} active={} shown={shown}",
                    names.join(","),
                    self.meta_sets.active.clone().unwrap_or_default().replace(' ', "_")
                );
            }
            _ => Err("METASET save|load|delete <name> | fields <key,key|all> | list".to_string()),
        };
        match r {
            Ok(()) => {
                self.save_meta_sets();
                "OK".to_string()
            }
            Err(e) => format!("ERR {e}"),
        }
    }
}
