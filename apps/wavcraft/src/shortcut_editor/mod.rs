//! Edit › Keyboard Shortcuts…: a searchable list of commands with their chords. Select a command,
//! press "Assign", then the new chord; a chord another command has asks first (reassign or cancel).
//! The dialog only reports what the user chose ([`Change`]); the app applies and saves it.

mod capture;
mod dialog;
mod keyboard;
#[cfg(test)]
mod unit_tests;

use wavcraft_core::keyboard::Mods;
use wavcraft_core::shortcuts::{Command, Shortcut};

/// The commands the list shows: a release build leaves out the ones v1 rules out
/// ([`crate::v1::command_offered_in`]).
pub fn listed(release: bool) -> impl Iterator<Item = Command> {
    Command::all().into_iter().filter(move |c| crate::v1::command_offered_in(release, c.name()))
}

/// What the user chose in the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Give `command` the chord; `reassign` takes it from the command that has it.
    Assign { command: Command, chord: Shortcut, reassign: bool },
    /// Remove all of the command's chords.
    Clear(Command),
    /// Restore Defaults.
    Reset,
    /// Save the keys as a named set, and use it.
    SaveSet(String),
    /// Use a saved set (`default` is the shipped table).
    SwitchSet(String),
    /// Delete a saved set.
    DeleteSet(String),
}

/// A chord that needs the user's answer: it is another command's now.
struct Pending {
    command: Command,
    chord: Shortcut,
    holder: Command,
}

#[derive(Default)]
pub struct ShortcutDialog {
    filter: String,
    selected: Option<Command>,
    /// Waiting for the chord to assign to `selected`.
    capturing: bool,
    pending: Option<Pending>,
    message: Option<String>,
    /// The modifiers the drawn keyboard shows bindings for.
    mods: Mods,
    /// A key clicked on the drawn keyboard: the list shows only the commands on it.
    key_filter: Option<&'static str>,
    /// The name typed for Save As.
    set_name: String,
}

impl ShortcutDialog {
    /// Whether the next key press is meant for the dialog (the app must not run it as a command).
    pub fn capturing(&self) -> bool {
        self.capturing
    }

    /// Wait for a chord, as the Assign button does.
    #[cfg(test)]
    pub fn start_capture(&mut self) {
        self.capturing = true;
    }
}
