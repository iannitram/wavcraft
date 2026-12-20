//! Key-chord capture and conflict detection when assigning a new shortcut.

use super::{Change, Pending, ShortcutDialog};
use egui::Key;
use wavcraft_core::shortcuts::{Keymap, Shortcut};

impl ShortcutDialog {
    /// Read the chord pressed this frame (while waiting for one).
    pub(super) fn capture(&mut self, ctx: &egui::Context, keymap: &Keymap) -> Option<Change> {
        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, repeat: false, .. } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        let (key, mods) = pressed?;
        if key == Key::Escape {
            self.capturing = false;
            return None;
        }
        let command = self.selected?;
        let Some(chord) = Shortcut::from_parts(mods.command, mods.shift, mods.alt, key.name()) else {
            self.message = Some(format!("{} can't be used in a shortcut.", key.name()));
            self.capturing = false;
            return None;
        };
        self.capturing = false;
        match keymap.resolve(chord).filter(|h| *h != command) {
            Some(holder) => {
                self.pending = Some(Pending { command, chord, holder });
                None
            }
            None => Some(Change::Assign { command, chord, reassign: false }),
        }
    }
}
