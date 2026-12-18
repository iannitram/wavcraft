//! Export and import of the application settings as one file, and the preference reset (A017,
//! A290).
//!
//! The settings live in the config folder (`dirs::config_dir()/wavcraft`): `settings.txt`, and
//! when they exist `shortcuts.txt` (shortcut overrides) and `workspaces/<name>.txt` (saved
//! workspaces). Neither of the last two is written by the app yet; the bundle carries them so a
//! later feature's files travel with the rest without a change here.
//!
//! The bundle is one text file:
//!
//! ```text
//! WAVCRAFT-SETTINGS 1
//! file settings.txt 54
//! <exactly 54 bytes of UTF-8>
//! file shortcuts.txt 12
//! <exactly 12 bytes>
//! end
//! ```
//!
//! [`Bundle::parse`] checks everything before [`apply`] touches a file: the header, each name
//! (only the three kinds above, no folders, no `..`), sizes, that every file is text, and that
//! `settings.txt` is present and made only of keys this version knows. A bundle that fails any
//! check changes nothing. [`apply`] writes the new files beside the old ones first, then moves
//! each old file aside as `<name>.old` (replacing an older `.old`) and renames the new one in.

mod apply;
mod codec;
mod format;
mod reset;
#[cfg(test)]
mod tests;

pub use apply::{apply, export, import, read_checked};
pub use format::{Bundle, MAGIC, MAX_BUNDLE_BYTES, MAX_FILES, SETTINGS_FILE, SHORTCUTS_FILE, is_bundle_name};
pub use reset::reset_preferences;
