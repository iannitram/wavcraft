//! The effect dialog (f14, B006), styled after "Effect - <name>" windows: the Presets row with
//! each effect's factory presets ([`wavcraft_core::effects::factory_presets`]), the body
//! ([`crate::effect_bodies`]: custom layout where provided, else every setting as a labelled
//! slider), and Power, Preview, Apply and Close ([`crate::effect_frame`]). Normalize uses a
//! compact process dialog; the Parametric Equalizer has its own window
//! ([`crate::parametric_eq_ui`]). It only edits the values; the app applies them.

mod controls;
mod presets;
mod state;
#[cfg(test)]
mod tests;
mod ui;

pub use state::{Answer, EffectDialog};
