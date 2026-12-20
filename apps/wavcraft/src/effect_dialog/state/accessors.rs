//! Accessors, preview change-tracking, and reset helpers for [`EffectDialog`].

use wavcraft_core::effects::{self, Effect, ParamDesc};
use wavcraft_core::generate;

use super::EffectDialog;

impl EffectDialog {
    /// The effect being edited. Panics for a generator dialog; see [`EffectDialog::id`].
    pub fn effect(&self) -> &'static dyn Effect {
        effects::all()[usize::from(self.index)]
    }

    /// The effect's or generator's id.
    pub fn id(&self) -> &'static str {
        if self.generator { generate::all()[usize::from(self.index)].id() } else { self.effect().id() }
    }

    /// The effect's or generator's display name.
    pub(in super::super) fn name(&self) -> &'static str {
        if self.generator { generate::all()[usize::from(self.index)].name() } else { self.effect().name() }
    }

    /// The parameter descriptors for the open effect or generator.
    pub(in super::super) fn descs(&self) -> &'static [ParamDesc] {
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
