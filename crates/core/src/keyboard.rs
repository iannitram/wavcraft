//! The visual keyboard's logic (roadmap A292): an ANSI layout of key names, and which keys have a
//! binding for a set of modifiers. The dialog draws it; nothing here knows about drawing.

use crate::shortcuts::{Command, Keymap};

mod layout;

pub use layout::{ANSI_ROWS, KeyCap};

/// Modifiers as the drawn keyboard and the control channel hold them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Mods {
    /// `Ctrl+Shift`, `Alt`, `none` (or empty): modifiers in any order and case, with the same
    /// spellings a chord accepts.
    pub fn parse(text: &str) -> Result<Mods, String> {
        let mut mods = Mods::default();
        for m in text.split('+').map(str::trim).filter(|m| !m.is_empty() && !m.eq_ignore_ascii_case("none")) {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmd" | "command" | "primary" | "⌘" => mods.cmd = true,
                "shift" | "⇧" => mods.shift = true,
                "alt" | "option" | "opt" | "⌥" => mods.alt = true,
                other => return Err(format!("unknown modifier {other:?}")),
            }
        }
        Ok(mods)
    }

    /// `Ctrl+Alt+Shift` style text (`none` for no modifier), as the control channel answers.
    pub fn text(&self) -> String {
        let parts: Vec<&str> = [(self.cmd, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")].iter().filter(|(on, _)| *on).map(|(_, n)| *n).collect();
        if parts.is_empty() { "none".to_string() } else { parts.join("+") }
    }
}

impl Keymap {
    /// The keys that run a command with exactly these modifiers held, with the command, in
    /// table order.
    pub fn keys_with(&self, mods: Mods) -> Vec<(&'static str, Command)> {
        self.bindings()
            .iter()
            .filter(|b| b.chord.cmd == mods.cmd && b.chord.shift == mods.shift && b.chord.alt == mods.alt)
            .map(|b| (b.chord.key, b.command))
            .collect()
    }

    /// The commands with a chord on this key, whatever its modifiers, in table order.
    pub fn commands_on_key(&self, key: &str) -> Vec<Command> {
        let mut out: Vec<Command> = Vec::new();
        for b in self.bindings().iter().filter(|b| b.chord.key == key) {
            if !out.contains(&b.command) {
                out.push(b.command);
            }
        }
        out
    }
}
