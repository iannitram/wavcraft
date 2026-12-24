//! Keyboard shortcuts as data (roadmap A295): one table of `command -> key chord`, kept apart
//! from the action table so a branch that adds a command adds a row here and touches no code.
//!
//! - [`BINDINGS`] is the default table: Adobe Audition's default keys (only the binding is
//!   matched, never Adobe's text) for every command that exists. A chord's `cmd` flag means
//!   "the platform's command key": Command on a Mac, Ctrl on Windows and Linux, so one row
//!   carries both variants ([`Shortcut::text`] spells either).
//! - [`Command`] is what a chord runs: a row of the action table, or one of the few window
//!   commands that are not in it (Open, Save, Save As, Play/Stop).
//! - [`Keymap`] is the table in use. [`Keymap::new`] holds the defaults and checks them for two
//!   commands sharing a chord ([`conflicts`], and the tests). It is the seam for the user's
//!   override file (roadmap A291, the editor): [`Keymap::with_overrides`] takes a list of
//!   `(chord, command)` replacements. The editor's operations ([`Keymap::assign`],
//!   [`Keymap::assign_reassign`], [`Keymap::clear`], [`Keymap::reset`]; f46) change a keymap, and
//!   [`Keymap::overrides`] reads off how it differs from the defaults: [`Overrides`] is that
//!   difference, written to and read from `shortcuts.txt` in the config folder ([`load`], [`save`]).
//! - The control channel's `KEY <chord>` runs [`Keymap::resolve`] on a chord typed as text
//!   (`Ctrl+Shift+Z`, `Cmd+Z`, `Space`, `F3`), parsed by [`Shortcut::parse`].

mod chord;
mod command;
mod defaults;
mod keymap;
mod persistence;

pub use chord::Shortcut;
pub use command::Command;
pub use defaults::{BINDINGS, Binding};
pub use keymap::{Conflict, Keymap, conflicts, tooltip};
pub use persistence::{MAX_SHORTCUTS_FILE_BYTES, Overrides, default_path, load, save};

#[cfg(test)]
mod tests {
    use std::io;

    use crate::actions::ActionId;

    use super::*;

    // Catches: keymap check failing with conflict or Ctrl+F not resolving to transcript.find.
    #[test]
    fn keymap_check_ok_and_ctrl_f_resolves_to_find() {
        let map = Keymap::new();
        assert_eq!(map.check(), Ok(()));
        assert_eq!(map.resolve_text("Ctrl+F"), Ok(Command::Action(ActionId::TranscriptFind)));
    }

    #[test]
    fn load_rejects_oversized_shortcut_file() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("wavcraft-shortcuts-oversized-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("shortcuts.txt");
        let f = std::fs::File::create(&path)?;
        f.set_len(MAX_SHORTCUTS_FILE_BYTES + 1)?;
        drop(f);
        let (map, warning) = load(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(map.check(), Ok(()));
        assert!(warning.as_deref().is_some_and(|w| w.contains("too large")));
        Ok(())
    }

    /// `/dev/zero` reports no length and never ends: the read must stop at the limit, not run on.
    #[cfg(target_os = "linux")]
    #[test]
    fn load_stops_reading_an_endless_file_at_the_limit() {
        let zero = std::path::Path::new("/dev/zero");
        if !zero.exists() {
            return;
        }
        let (map, warning) = load(zero);
        assert_eq!(map.check(), Ok(()));
        assert!(warning.as_deref().is_some_and(|w| w.contains("too large")), "{warning:?}");
    }

    /// menus-30: the four arrow keys are drawn as arrows.
    #[test]
    fn menus_draw_every_arrow_key_as_an_arrow() {
        for (name, arrow) in [("ArrowUp", "↑"), ("ArrowDown", "↓"), ("ArrowLeft", "←"), ("ArrowRight", "→"), ("Backtick", "`")] {
            let chord = super::Shortcut::parse(name).expect(name);
            assert!(chord.text(false).ends_with(arrow) && chord.text(true).ends_with(arrow), "{name}");
            assert_eq!(chord.to_ascii(), name);
        }
    }
}
