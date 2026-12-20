use wavcraft_core::effects::{self, Effect, ParamDesc};
use wavcraft_core::generate;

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

/// An open dialog: which effect (its index in [`effects::all`]) and the values being edited.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectDialog {
    /// Index into [`effects::all`], or into [`generate::all`] when `generator`.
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

    /// The effect being edited. Panics for a generator dialog; see [`EffectDialog::id`].
    pub fn effect(&self) -> &'static dyn Effect {
        effects::all()[usize::from(self.index)]
    }

    /// The effect's or generator's id.
    pub fn id(&self) -> &'static str {
        if self.generator { generate::all()[usize::from(self.index)].id() } else { self.effect().id() }
    }

    pub(super) fn name(&self) -> &'static str {
        if self.generator { generate::all()[usize::from(self.index)].name() } else { self.effect().name() }
    }

    pub(super) fn descs(&self) -> &'static [ParamDesc] {
        if self.generator { generate::all()[usize::from(self.index)].parameters() } else { self.effect().parameters() }
    }

    /// Back to the defaults.
    pub fn reset(&mut self) {
        self.values = self.descs().iter().map(|p| p.default).collect();
    }

    /// Whether the dialog offers the live Preview button. Every effect does; a generator keeps
    /// its own one-shot Preview button instead.
    pub fn offers_preview(&self) -> bool {
        !self.generator && self.id() != "normalize"
    }

    /// The Power button's state when it changed since last asked: off plays the live preview
    /// dry, as Audition's power button does.
    pub fn take_changed_power(&mut self) -> Option<bool> {
        if self.frame.power == self.power_sent {
            return None;
        }
        self.power_sent = self.frame.power;
        Some(self.power_sent)
    }

    /// Whether the Power button is on.
    pub fn power(&self) -> bool {
        self.frame.power
    }

    /// The values to send to the preview worker, when they differ from those last sent. Returns
    /// `None` on an unchanged frame: one message per frame in which the values changed; an
    /// unchanged frame gives none.
    pub fn take_changed_values(&mut self) -> Option<Vec<f64>> {
        if self.values == self.sent {
            return None;
        }
        self.sent = self.values.clone();
        Some(self.sent.clone())
    }

    /// Set the name the Presets menu saves under (what the user types there); the tests use it.
    #[cfg(test)]
    pub fn set_preset_name(&mut self, name: &str) {
        self.preset_name = name.to_string();
    }

    /// What the last preset action said; empty when there has been none.
    #[cfg(test)]
    pub fn note(&self) -> &str {
        &self.note
    }
}

/// Settings saved before an effect gained a setting: the missing ones take their defaults.
pub(super) fn fill_missing(effect: &dyn Effect, mut values: Vec<f64>) -> Vec<f64> {
    let descs = effect.parameters();
    if values.len() < descs.len() {
        values.extend(descs[values.len()..].iter().map(|d| d.default));
    }
    values
}
