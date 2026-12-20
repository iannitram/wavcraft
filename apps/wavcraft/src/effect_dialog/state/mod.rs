//! State types for the open effect or generator dialog.

mod accessors;
mod constructors;

pub(super) use constructors::fill_missing;

use crate::effect_bodies::BodyState;
use crate::effect_frame::FrameState;
use crate::parametric_eq_ui::PeqUiState;

/// What the user did with the dialog this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Ok,
    Cancel,
    /// A generator's Preview button (f21): play a short sample of the current settings.
    Preview,
    /// An effect's Preview button: start or stop the live preview (E6.2, E6.3).
    TogglePreview,
    /// The Noise Reduction dialog's Select Entire File button.
    SelectEntireFile,
}

/// An open dialog: which effect (its index in [`wavcraft_core::effects::all`]) and the values being edited.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectDialog {
    /// Index into [`wavcraft_core::effects::all`], or into [`wavcraft_core::generate::all`] when `generator`.
    pub index: u16,
    pub values: Vec<f64>,
    /// A Generate dialog (f21): same controls, plus a Preview button.
    pub generator: bool,
    /// Opened from the Effects Rack for this slot: OK stores the settings there instead of
    /// running the effect (f31).
    pub rack_slot: Option<usize>,
    /// Opened from the Multitrack Clip Effects Rack for this slot.
    pub mt_clip_rack_slot: Option<usize>,
    /// True while a live preview runs; the app sets it each frame. The Preview button then
    /// reads Stop Preview.
    pub preview_on: bool,
    /// The values last reported through [`EffectDialog::take_changed_values`].
    pub(super) sent: Vec<f64>,
    /// The name typed in the Presets menu for saving.
    pub(super) preset_name: String,
    /// What the last preset action said.
    pub(super) note: String,
    /// UI-only state for the custom Parametric Equalizer dialog.
    pub(super) peq_ui: PeqUiState,
    /// The Audition frame's state (preset shown, favourite, Power) and the body's (tabs).
    pub(super) frame: FrameState,
    pub(super) body: BodyState,
    /// The Power state last reported through [`EffectDialog::take_changed_power`].
    pub(super) power_sent: bool,
    /// The file's channel count, for the In/Out line; the app sets it each frame.
    pub io_channels: usize,
}
