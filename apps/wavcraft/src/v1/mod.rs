//! What a release build offers (M5; docs/v1/v1.md, "Deliberately not in v1").
//!
//! The features v1 rules out keep their code, but a release build lists none of their menus or
//! panels. A debug build lists them all, so the work on them goes on as before. The panels are
//! gated in `wavcraft_core::panels::PanelSet` and the effects in `wavcraft_core::effects::listed`;
//! this module gates the menus, the Tools list, the Keyboard Shortcuts list and the Effects Rack's plugins.

mod features;
mod gates;
#[cfg(test)]
mod unit_tests;

/// Whether this is a release build gated to v1-only features (opt out with `--features full-ui`).
pub const RELEASE: bool = !cfg!(debug_assertions) && !cfg!(feature = "full-ui");

pub use features::{Feature, offered, offered_in};
pub use gates::{command_offered_in, effect_rows_in, save_formats_in, tool_offered_in};
