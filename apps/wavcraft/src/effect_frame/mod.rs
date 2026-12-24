//! Shared frame for effect dialogs: the Presets row (factory presets, then user presets, with
//! save, delete and favourite), the body in between, and the footer (In/Out channels, Power,
//! Preview, Apply, Close), plus shared widgets (tick-labelled horizontal slider, vertical
//! band slider, numeric value readout and titled group box).

use wavcraft_core::effects::factory_presets::DEFAULT;

mod footer_bar;
mod freq_axis;
mod presets;
mod sliders;
#[cfg(test)]
mod tests;
mod widgets;

pub use footer_bar::footer;
pub use freq_axis::{freq_grid, hz_x, x_hz};
pub use presets::{PresetAction, presets_row};
pub use sliders::{band_slider, slider_row, tick_slider, tick_text};
pub use widgets::{group, row_label, value_field, wide_group};

/// Width of a horizontal slider, and of a value readout.
pub const SLIDER_W: f32 = 150.0;
pub const VALUE_W: f32 = 56.0;

/// What the frame keeps while a dialog is open (not part of the effect's settings).
#[derive(Debug, Clone, PartialEq)]
pub struct FrameState {
    /// The preset name the Presets box shows.
    pub active_preset: String,
    pub favorite: bool,
    /// The Power button: off plays the preview dry.
    pub power: bool,
    /// The save-name box is open.
    pub save_open: bool,
}

impl Default for FrameState {
    fn default() -> Self {
        FrameState { active_preset: DEFAULT.to_string(), favorite: false, power: true, save_open: false }
    }
}
