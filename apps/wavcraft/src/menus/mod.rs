//! The menu bar, right-click menus, toolbar, Tools panel and Save As filters as plain data.
//!
//! The app turns entries into clicks, control-channel lines or drawn buttons. Fixed menu-bar
//! rows also hold their v1 feature gates; the test inventory uses those same rows and the
//! existing action, panel, effect, tool, shortcut and save-format sources.

pub mod bar;
mod commands;
mod effects;
#[cfg(test)]
pub(crate) mod inventory;
#[cfg(test)]
mod tests;
mod tools;

pub use commands::{Cmd, Entry, Item, Menu, menu_item};
pub use effects::{EFFECT_GROUPS, EFFECTS_TOP, FAVORITES, effect_group, effects_extra, favorite_action};
#[cfg(test)]
pub use inventory::bar_labels;
pub use tools::{TOOLS, glyph, toolbar, toolbar_buttons, toolbar_item};

/// Extra Save As container filters, after the format filters, in dialog order.
pub const SAVE_CONTAINER_FILTERS: &[(&str, &[&str])] = &[("Sony Wave64", &["w64"]), ("Apple CAF", &["caf"]), ("Sun/NeXT AU", &["au"])];
