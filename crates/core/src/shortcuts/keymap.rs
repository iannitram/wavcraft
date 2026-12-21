//! Active shortcut binding table, chord resolution, menu/tooltip formatting, and conflict checks.

mod edit;

use super::chord::Shortcut;
use super::command::Command;
use super::defaults::{BINDINGS, Binding};

/// Chords bound to more than one command in `bindings`, as `(chord, first, second)`.
pub fn conflicts(bindings: &[Binding]) -> Vec<(Shortcut, Command, Command)> {
    let mut out = Vec::new();
    for (i, a) in bindings.iter().enumerate() {
        for b in &bindings[i + 1..] {
            if a.chord == b.chord && a.command != b.command {
                out.push((a.chord, a.command, b.command));
            }
        }
    }
    out
}

/// The shortcuts in use: the defaults, with any overrides applied.
#[derive(Debug, Clone)]
pub struct Keymap {
    bindings: Vec<Binding>,
}

/// Hover text for a button: `label` and its keys, "Undo (Ctrl+Z)", "Redo (Ctrl+Shift+Z, Ctrl+Y)".
/// Without keys it is just the label.
pub fn tooltip(label: &str, keys: &[Shortcut], mac: bool) -> String {
    if keys.is_empty() {
        return label.to_string();
    }
    let list: Vec<String> = keys.iter().map(|k| k.text(mac)).collect();
    format!("{label} ({})", list.join(", "))
}

/// A chord that another command already has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conflict {
    pub chord: Shortcut,
    pub holder: Command,
}

impl Keymap {
    /// The defaults.
    pub fn new() -> Keymap {
        Keymap { bindings: BINDINGS.to_vec() }
    }

    /// The defaults with `overrides` applied: a chord listed here runs its command and no longer
    /// runs what it ran before; a command listed here loses its default chords and keeps only the
    /// ones listed. The seam for the user's key file (A291): that row parses a file into these
    /// pairs and calls this. Fails, changing nothing, when the result has a chord on two commands.
    pub fn with_overrides(overrides: &[(Shortcut, Command)]) -> Result<Keymap, String> {
        let mut bindings: Vec<Binding> =
            BINDINGS.iter().filter(|b| !overrides.iter().any(|(chord, command)| *chord == b.chord || *command == b.command)).copied().collect();
        bindings.extend(overrides.iter().map(|(chord, command)| Binding { command: *command, chord: *chord }));
        let map = Keymap { bindings };
        match map.check() {
            Ok(()) => Ok(map),
            Err(e) => Err(e),
        }
    }

    /// `Err` naming every chord that two commands share.
    pub fn check(&self) -> Result<(), String> {
        let found = conflicts(&self.bindings);
        if found.is_empty() {
            return Ok(());
        }
        let list: Vec<String> = found.iter().map(|(chord, a, b)| format!("{chord} is bound to both {} and {}", a.name(), b.name())).collect();
        Err(list.join("; "))
    }

    /// The command a chord runs.
    pub fn resolve(&self, chord: Shortcut) -> Option<Command> {
        self.bindings.iter().find(|b| b.chord == chord).map(|b| b.command)
    }

    /// The command a chord typed as text runs (`Err` when the text is not a chord or nothing is
    /// bound to it).
    pub fn resolve_text(&self, text: &str) -> Result<Command, String> {
        let chord = Shortcut::parse(text)?;
        self.resolve(chord).ok_or_else(|| format!("no command is bound to {chord}"))
    }

    /// Every row, in table order.
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// The chords a command has, the first being the one a menu shows.
    pub fn chords(&self, command: Command) -> impl Iterator<Item = Shortcut> + '_ {
        self.bindings.iter().filter(move |b| b.command == command).map(|b| b.chord)
    }

    /// How a menu shows the command's first chord (empty when it has none).
    pub fn menu_text(&self, command: Command, mac: bool) -> String {
        self.chords(command).next().map(|c| c.text(mac)).unwrap_or_default()
    }

    /// Hover text for a command: its label and every chord bound to it (A350).
    pub fn tooltip(&self, command: Command, label: &str, mac: bool) -> String {
        let keys: Vec<Shortcut> = self.chords(command).collect();
        tooltip(label, &keys, mac)
    }
}

impl PartialEq for Keymap {
    /// Same chords on every command (the order of rows does not matter).
    fn eq(&self, other: &Keymap) -> bool {
        Command::all().into_iter().all(|c| self.chords(c).eq(other.chords(c)))
    }
}

impl Default for Keymap {
    /// Return the default keymap bindings.
    fn default() -> Keymap {
        Keymap::new()
    }
}
