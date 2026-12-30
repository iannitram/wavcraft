//! Shortcut control queries and shortcut editor dialog rendering.

use crate::app::*;

impl WaveApp {
    /// `SHORTCUTS` and `SHORTCUT set|clear|reset` on the control channel (see `control.rs`).
    pub(in crate::app) fn shortcut_request(&mut self, verb: &str, rest: &str) -> String {
        if verb == "SHORTCUTS" {
            let mut out = String::from("OK");
            for command in Command::all() {
                let chords: Vec<String> = self.keymap.chords(command).map(|c| c.to_ascii()).collect();
                out.push_str(&format!(" {}={}", command.name(), if chords.is_empty() { "-".to_string() } else { chords.join("|") }));
            }
            return out;
        }
        let words: Vec<&str> = rest.split_whitespace().collect();
        let find = |name: &str| Command::from_name(name).ok_or_else(|| format!("no command named {name:?}"));
        let change = match words.as_slice() {
            ["reset"] => Ok(Change::Reset),
            ["clear", name] => find(name).map(Change::Clear),
            ["set", name, chord] | ["set", name, chord, "reassign"] => {
                find(name).and_then(|command| Shortcut::parse(chord).map(|chord| Change::Assign { command, chord, reassign: words.len() == 4 }))
            }
            _ => Err("SHORTCUT set <command> <chord> [reassign] | clear <command> | reset".to_string()),
        };
        match change.and_then(|c| self.change_shortcuts(c)) {
            Ok(m) => format!("OK {m}"),
            Err(e) => format!("ERR {e}"),
        }
    }

    /// Edit › Keyboard Shortcuts… (f46, f60), while it is open.
    pub(in crate::app) fn shortcut_dialog_ui(&mut self, ctx: &egui::Context) {
        if let Some(mut dialog) = self.shortcut_dialog.take() {
            let sets = self.shortcut_sets.as_ref().map(SetStore::list).unwrap_or_default();
            let active = self.shortcut_sets.as_ref().and_then(SetStore::active);
            let (open, change) = dialog.show(ctx, &self.keymap, cfg!(target_os = "macos"), &sets, active.as_deref());
            if let Some(change) = change
                && let Err(e) = self.change_shortcuts(change)
            {
                self.error = Some(e);
            }
            if open {
                self.shortcut_dialog = Some(dialog);
            }
        }
    }
}
