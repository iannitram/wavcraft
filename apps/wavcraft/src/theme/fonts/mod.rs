//! System fallback font discovery, validation, and installation into egui (M3.11).

mod candidates;
mod install;
mod loader;

#[cfg(test)]
pub(super) use candidates::system_fallback_groups;
pub use install::{build_font_definitions_with_fallbacks, install_system_fallback_fonts, install_system_fallback_fonts_from};
#[cfg(test)]
pub(super) use loader::read_font_file;
