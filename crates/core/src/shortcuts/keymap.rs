use super::chord::Shortcut;
use super::command::Command;
use super::defaults::{BINDINGS, Binding};
use super::persistence::Overrides;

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

    /// Give `command` exactly the one chord `chord` (its other chords go). Refused, changing
    /// nothing, when another command has the chord: the editor then asks, and calls
    /// [`Keymap::assign_reassign`] if the user agrees.
    pub fn assign(&mut self, command: Command, chord: Shortcut) -> Result<(), Conflict> {
        if let Some(holder) = self.resolve(chord).filter(|h| *h != command) {
            return Err(Conflict { chord, holder });
        }
        self.bindings.retain(|b| b.command != command);
        self.bindings.push(Binding { command, chord });
        Ok(())
    }

    /// Like [`Keymap::assign`], but takes the chord from the command that has it (which keeps
    /// its other chords, if any). Returns that command.
    pub fn assign_reassign(&mut self, command: Command, chord: Shortcut) -> Option<Command> {
        let holder = self.resolve(chord).filter(|h| *h != command);
        self.bindings.retain(|b| b.command != command && b.chord != chord);
        self.bindings.push(Binding { command, chord });
        holder
    }

    /// Take every chord off `command`.
    pub fn clear(&mut self, command: Command) {
        self.bindings.retain(|b| b.command != command);
    }

    /// Back to the defaults.
    pub fn reset(&mut self) {
        *self = Keymap::new();
    }

    /// Whether every command has exactly its default chords.
    pub fn is_default(&self) -> bool {
        self.overrides().entries.is_empty()
    }

    /// How this keymap differs from the defaults: each command whose chords are not its default
    /// ones, with the chords it has (none if cleared).
    pub fn overrides(&self) -> Overrides {
        let mut entries = Vec::new();
        for command in Command::all() {
            let now: Vec<Shortcut> = self.chords(command).collect();
            let default: Vec<Shortcut> = BINDINGS.iter().filter(|b| b.command == command).map(|b| b.chord).collect();
            if now != default {
                entries.push((command, now));
            }
        }
        Overrides { entries }
    }

    /// The defaults with `overrides` applied, through [`Keymap::with_overrides`]. Fails when
    /// the result has a chord on two commands.
    pub fn from_overrides(overrides: &Overrides) -> Result<Keymap, String> {
        let pairs: Vec<(Shortcut, Command)> = overrides.entries.iter().flat_map(|(command, chords)| chords.iter().map(|c| (*c, *command))).collect();
        let mut map = Keymap::with_overrides(&pairs)?;
        for (command, chords) in &overrides.entries {
            if chords.is_empty() {
                map.clear(*command);
            }
        }
        Ok(map)
    }
}

impl PartialEq for Keymap {
    /// Same chords on every command (the order of rows does not matter).
    fn eq(&self, other: &Keymap) -> bool {
        Command::all().into_iter().all(|c| self.chords(c).eq(other.chords(c)))
    }
}

impl Default for Keymap {
    fn default() -> Keymap {
        Keymap::new()
    }
}
