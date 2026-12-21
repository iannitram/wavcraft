//! Keymap mutation operations and override diff extraction and reconstruction.

use super::super::chord::Shortcut;
use super::super::command::Command;
use super::super::defaults::{BINDINGS, Binding};
use super::super::persistence::Overrides;
use super::{Conflict, Keymap};

impl Keymap {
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
