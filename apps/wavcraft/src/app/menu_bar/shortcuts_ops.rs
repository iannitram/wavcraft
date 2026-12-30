//! Shortcut editing, active set switching, and shortcut set control requests.

use crate::app::*;

impl WaveApp {
    /// Apply a shortcut change and save the key file (f46, f60). `Err` says what went wrong (a
    /// conflict, or the file not saved: the change still holds until the app closes).
    pub(in crate::app) fn change_shortcuts(&mut self, change: Change) -> Result<String, String> {
        let edits_keys = matches!(change, Change::Assign { .. } | Change::Clear(_));
        let outcome = match change {
            Change::Assign { command, chord, reassign: false } => self
                .keymap
                .assign(command, chord)
                .map(|()| format!("{} is {}", command.name(), chord.to_ascii()))
                .map_err(|c| format!("conflict: {} is already {}", c.chord.to_ascii(), c.holder.name()))?,
            Change::Assign { command, chord, reassign: true } => match self.keymap.assign_reassign(command, chord) {
                Some(old) => format!("{} is {} (taken from {})", command.name(), chord.to_ascii(), old.name()),
                None => format!("{} is {}", command.name(), chord.to_ascii()),
            },
            Change::Clear(command) => {
                self.keymap.clear(command);
                format!("{} has no chord", command.name())
            }
            Change::Reset => {
                self.keymap.reset();
                self.set_active_set(None);
                "default shortcuts restored".to_string()
            }
            Change::SaveSet(name) => {
                let store = self.shortcut_sets.as_ref().ok_or("no config folder to keep sets in")?;
                let name = store.save(&name, &self.keymap)?;
                self.set_active_set(Some(&name));
                format!("saved the shortcut set {name}")
            }
            Change::SwitchSet(name) => {
                let store = self.shortcut_sets.as_ref().ok_or("no config folder to keep sets in")?;
                let map = store.load(&name)?;
                self.keymap = map;
                let active = (!name.eq_ignore_ascii_case(DEFAULT_SET)).then_some(name.as_str());
                self.set_active_set(active);
                format!("switched to the shortcut set {}", if active.is_some() { name.as_str() } else { DEFAULT_SET })
            }
            Change::DeleteSet(name) => {
                let store = self.shortcut_sets.as_ref().ok_or("no config folder to keep sets in")?;
                let was_active = store.active().as_deref() == Some(name.as_str());
                store.delete(&name)?;
                if was_active {
                    // The set in use is gone: back to the shipped table.
                    self.keymap.reset();
                    self.set_active_set(None);
                }
                format!("deleted the shortcut set {name}")
            }
        };
        // Edits to the set in use are kept in it.
        if edits_keys
            && let (Some(store), Some(active)) = (&self.shortcut_sets, self.shortcut_sets.as_ref().and_then(SetStore::active))
            && let Err(e) = store.save(&active, &self.keymap)
        {
            log::warn!(target: "wavcraft", "{e}");
        }
        if let Err(e) = self.keymap.check() {
            log::error!(target: "wavcraft", "keyboard shortcuts conflict: {e}");
        }
        if let Some(path) = &self.shortcuts_path
            && let Err(e) = wavcraft_core::shortcuts::save(path, &self.keymap)
        {
            return Err(format!("changed, but the key file {} could not be saved: {e}", path.display()));
        }
        Ok(outcome)
    }

    /// Remember which set is in use (`None`: the default). A failure is logged, not fatal.
    pub(in crate::app) fn set_active_set(&self, name: Option<&str>) {
        if let Some(store) = &self.shortcut_sets
            && let Err(e) = store.set_active(name)
        {
            log::warn!(target: "wavcraft", "could not remember the active shortcut set: {e}");
        }
    }

    /// `SHORTCUTSETS`, `SHORTCUTSET save|switch|delete <name>` and `KEYBOARD <mods>` on the
    /// control channel (see `control.rs`).
    pub(in crate::app) fn shortcut_set_request(&mut self, verb: &str, rest: &str) -> String {
        match verb {
            "SHORTCUTSETS" => {
                let Some(store) = &self.shortcut_sets else { return "ERR no config folder to keep sets in".to_string() };
                let active = store.active().unwrap_or_else(|| DEFAULT_SET.to_string());
                format!("OK active={active} sets={}", store.list().join("|"))
            }
            "KEYBOARD" => match Mods::parse(rest) {
                Ok(mods) => {
                    let keys: Vec<String> = self.keymap.keys_with(mods).iter().map(|(k, c)| format!("{k}={}", c.name())).collect();
                    format!("OK mods={} keys={}", mods.text(), keys.join(" "))
                }
                Err(e) => format!("ERR {e}"),
            },
            _ => {
                let (action, name) = rest.split_once(char::is_whitespace).map(|(a, n)| (a, n.trim())).unwrap_or((rest.trim(), ""));
                let change = match action {
                    "save" => Ok(Change::SaveSet(name.to_string())),
                    "switch" => Ok(Change::SwitchSet(name.to_string())),
                    "delete" => Ok(Change::DeleteSet(name.to_string())),
                    _ => Err("SHORTCUTSET save|switch|delete <name>".to_string()),
                };
                match change.and_then(|c| self.change_shortcuts(c)) {
                    Ok(m) => format!("OK {m}"),
                    Err(e) => format!("ERR {e}"),
                }
            }
        }
    }
}
