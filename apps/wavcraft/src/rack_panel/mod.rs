//! The Effects Rack panel (f31): a docked panel (`rack`) with the rack's slots (effect, power, settings), the
//! master power, input and output gain and Mix, rack and effect presets, Preview and Apply. It
//! edits a [`RackConfig`]; the app pushes that to the player and runs Apply.

mod commands;
mod scan;
#[cfg(test)]
mod tests;
mod ui;

use wavcraft_core::effects;
use wavcraft_core::presets::Presets;
use wavcraft_core::rack::RackConfig;

use crate::effect_dialog::EffectDialog;
use crate::v1::{self, Feature};

/// The built-in effects the slot picker lists: only those that can stream (`effects::can_stream`);
/// a release build also leaves out the effects v1 rules out (`effects::OUT_OF_V1`).
pub fn slot_effects(release: bool) -> Vec<&'static dyn effects::Effect> {
    effects::listed(release).map(|(_, e)| e).filter(|e| effects::can_stream(*e)).collect()
}

/// The VST3 plugins the slot picker lists, as slot effect texts (`vst3:<name>`) of the plugins
/// the last scan found: none in a release build, since third-party plugins are out of v1
/// ([`Feature::Plugins`]).
pub fn slot_plugins(release: bool) -> Vec<String> {
    if !v1::offered_in(release, Feature::Plugins) {
        return Vec::new();
    }
    wavcraft_core::vst3::found().iter().map(|p| format!("{}{}", wavcraft_core::vst3::PREFIX, p.name)).collect()
}

/// What the panel asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Open the settings dialog for this slot.
    EditSlot(usize),
    /// Start or stop playback (the preview: play with the rack on).
    TogglePlay,
    /// Process the selection (or the file) through the rack.
    Apply,
}

pub struct RackPanel {
    pub config: RackConfig,
    /// The config last handed to the player.
    pub pushed: Option<RackConfig>,
    /// The name typed for saving a preset.
    name: String,
    /// What the last preset action said: an `OK …` or `ERR …` reply, or plain text.
    note: String,
    /// The name typed in a slot's menu for saving that effect's preset.
    slot_preset_name: String,
    /// The saved rack just named in Delete rack, for the window to ask about.
    pub(crate) delete_asked: Option<String>,
    presets: Option<Presets>,
    pub requests: Vec<Request>,
    /// A VST3 scan running in the background (f128).
    scan: Option<std::sync::mpsc::Receiver<wavcraft_core::vst3::ScanReport>>,
    /// How many scans have been started.
    scans: u64,
    /// The last finished scan's skipped bundles.
    skipped: Vec<String>,
}

impl RackPanel {
    pub fn new() -> RackPanel {
        RackPanel {
            config: RackConfig::new(),
            pushed: None,
            name: String::new(),
            note: String::new(),
            slot_preset_name: String::new(),
            delete_asked: None,
            presets: Presets::default_location(),
            requests: Vec::new(),
            scan: None,
            scans: 0,
            skipped: Vec::new(),
        }
    }

    /// The presets folder the Presets menus read and write (None when there is no config folder).
    pub fn preset_store(&self) -> Option<&Presets> {
        self.presets.as_ref()
    }

    /// Replace the presets folder; the tests use this to keep presets out of the config folder.
    #[cfg(test)]
    pub fn set_preset_store(&mut self, store: Option<Presets>) {
        self.presets = store;
    }

    fn presets(&self) -> Result<&Presets, String> {
        self.presets.as_ref().ok_or_else(|| "there is no config folder for presets on this machine".to_string())
    }

    /// Store the settings from a closed dialog into the slot it was opened for.
    pub fn set_slot_params(&mut self, slot: usize, index: u16, values: Vec<f64>) {
        if let Some(e) = effects::all().get(usize::from(index))
            && self.config.slots.get(slot).and_then(|s| s.effect.as_deref()) == Some(e.id())
        {
            self.config.slots[slot].params = values;
        }
    }

    /// The dialog for slot `slot`, on its current settings.
    pub fn dialog_for(&self, slot: usize) -> Option<EffectDialog> {
        let s = self.config.slots.get(slot)?;
        let index = effects::all().iter().position(|e| Some(e.id()) == s.effect.as_deref())?;
        let mut d = EffectDialog::new(index as u16, Some(s.params.clone()))?;
        d.rack_slot = Some(slot);
        Some(d)
    }
}
