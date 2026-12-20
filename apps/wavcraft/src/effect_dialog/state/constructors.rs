//! Constructors and parameter-default padding helpers for [`EffectDialog`].

use wavcraft_core::effects::{self, Effect};
use wavcraft_core::generate;

use crate::effect_bodies::BodyState;
use crate::effect_frame::FrameState;
use crate::parametric_eq_ui::PeqUiState;

use super::EffectDialog;

impl EffectDialog {
    /// Open for the effect at `index`, starting from `values` when they suit it, else the
    /// defaults.
    pub fn new(index: u16, values: Option<Vec<f64>>) -> Option<EffectDialog> {
        let effect = effects::all().get(usize::from(index))?;
        let values = values
            .map(|v| fill_missing(*effect, v))
            .filter(|v| effects::validate(*effect, v).is_ok())
            .unwrap_or_else(|| effects::Params::defaults(*effect));
        Some(EffectDialog {
            index,
            sent: values.clone(),
            values,
            generator: false,
            rack_slot: None,
            mt_clip_rack_slot: None,
            preview_on: false,
            preset_name: String::new(),
            note: String::new(),
            peq_ui: PeqUiState::default(),
            frame: FrameState::default(),
            body: BodyState::default(),
            power_sent: true,
            io_channels: 2,
        })
    }

    /// Open for the generator at `index` of [`generate::all`] (f21).
    pub fn new_generator(index: u16, values: Option<Vec<f64>>) -> Option<EffectDialog> {
        let g = generate::all().get(usize::from(index))?;
        let values = values.filter(|v| generate::validate(*g, v).is_ok()).unwrap_or_else(|| generate::defaults(*g));
        Some(EffectDialog {
            index,
            sent: values.clone(),
            values,
            generator: true,
            rack_slot: None,
            mt_clip_rack_slot: None,
            preview_on: false,
            preset_name: String::new(),
            note: String::new(),
            peq_ui: PeqUiState::default(),
            frame: FrameState::default(),
            body: BodyState::default(),
            power_sent: true,
            io_channels: 2,
        })
    }
}

/// Settings saved before an effect gained a setting: the missing ones take their defaults.
pub(in super::super) fn fill_missing(effect: &dyn Effect, mut values: Vec<f64>) -> Vec<f64> {
    let descs = effect.parameters();
    if values.len() < descs.len() {
        values.extend(descs[values.len()..].iter().map(|d| d.default));
    }
    values
}
