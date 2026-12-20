//! Workspaces (roadmap A009, A010): a named snapshot of the panel layout (which panels are shown,
//! the zones, the tab order, the front tabs and the zone sizes), kept as one small text file per
//! workspace in `<config dir>/wavcraft/workspaces/`.
//!
//! The built-in workspaces ([`BUILTIN`]: Default, Editing, Recording, Repair; roadmap A011) are
//! code, not files: each is its own arrangement and set of shown panels, none is ever written, saved
//! over or deleted, no saved workspace may take one of their names (compared without regard to
//! case), and resetting one gives back its built-in state. [`DEFAULT`] is the registry's own layout
//! (A001: the editor in the centre, the History panel on the right, Selection along the bottom). The workspace in use is remembered by the app in the settings file; this
//! module never touches a window.

mod builtin;
mod snapshot;
mod store;
#[cfg(test)]
mod tests;

pub use builtin::{BUILTIN, DEFAULT, builtin_name, is_builtin};
pub use snapshot::Snapshot;
pub use store::{MAX_NAME_CHARS, Workspaces, clean_name};
