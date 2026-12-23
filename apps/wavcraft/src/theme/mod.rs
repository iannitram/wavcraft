//! The one theme (M3): every colour the UI draws comes from here, as a named design value.
//!
//! There is a dark set and a light set of [`Palette`]. `WaveApp::apply_look` picks the set
//! each frame with [`set_theme`]; every panel reads [`pal`] when it paints, so switching between
//! dark and light changes every panel. Outside this module, UI code names a role
//! (`theme::pal().alert`), never a colour value. User-chosen colours (track, marker and wave
//! colours from the settings) go through [`rgb`] and [`rgba`]; the standing tests in this module
//! fail on any other `Color32` constructor or named colour in the UI sources.
//!
//! The fixed values (`white`, `black`, `CHANNEL`) are the same in all sets on purpose.
//!
//! Sizes are named here too, in [`Metrics`]: panels read [`metrics`], which gives the defaults or,
//! with Large controls on ([`set_large`], M4), 44 px controls and handle grabs.

mod contrast;
mod fonts;
mod metrics;
mod palette;
mod style;
#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub use contrast::contrast_ratio;
pub use contrast::ink_on;
pub use contrast::wave_on;
pub use fonts::install_system_fallback_fonts;
#[allow(unused_imports)]
pub use fonts::{build_font_definitions_with_fallbacks, install_system_fallback_fonts_from};
#[allow(unused_imports)]
pub use metrics::{DEFAULT_METRICS, Metrics, metrics_for};
pub use metrics::{metrics, set_large};
pub use palette::{CHANNEL, rgb, rgba, selection_edge, selection_ground, selection_veil, with_alpha};
#[allow(unused_imports)]
pub use palette::{CHARCOAL, CHARCOAL_GREEN, CLASSIC, DARK, LIGHT, Palette};
pub use style::{ThemeSet, pal, set_green_accent, set_theme, visuals_for_accent};
#[allow(unused_imports)]
pub use style::{active_set, green_accent};
#[cfg(test)]
pub use style::{set_dark, visuals_for};

/// Tests that switch the set showing hold this while they run: the switch is one flag for the whole
/// process and tests run on several threads.
#[cfg(test)]
pub(crate) static SET_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
