//! Named presets (f31): the settings of one effect, or of the whole Effects Rack, saved as small
//! text files in WavCraft's config folder and read back later.
//!
//! Layout under the presets folder: `<effect id>/<name>.preset` for an effect (`key=value` per
//! line) and `rack/<name>.preset` for a rack. The names are the user's own; WavCraft ships none.

use std::path::PathBuf;

use crate::effects;
use crate::rack::RackConfig;

mod format;
mod storage;
#[cfg(test)]
mod tests;

/// The folder name used for rack presets (no effect has this id).
pub const RACK: &str = "rack";

/// A presets folder.
#[derive(Debug, Clone)]
pub struct Presets {
    root: PathBuf,
}

impl Presets {
    /// At `root`; nothing is created until a preset is saved.
    pub fn at(root: impl Into<PathBuf>) -> Presets {
        Presets { root: root.into() }
    }

    /// The default place: `presets` in WavCraft's config folder (next to `settings.txt`).
    pub fn default_location() -> Option<Presets> {
        dirs::config_dir().map(|d| Presets::at(d.join("wavcraft").join("presets")))
    }

    /// Save an effect's settings (checked against its ranges) under `name`, replacing any.
    pub fn save_effect(&self, effect: &str, name: &str, params: &[f64]) -> Result<(), String> {
        let e = effects::find(effect).ok_or_else(|| format!("no effect named {effect:?}"))?;
        effects::validate(e, params)?;
        storage::write(&storage::file(&self.root, effect, name)?, &format::effect_text(e.parameters().iter().map(|p| p.id), params))
    }

    /// The settings saved under `name`, checked again on the way back.
    pub fn load_effect(&self, effect: &str, name: &str) -> Result<Vec<f64>, String> {
        let e = effects::find(effect).ok_or_else(|| format!("no effect named {effect:?}"))?;
        let text = storage::read(&storage::file(&self.root, effect, name)?, name)?;
        format::parse_effect(e, &text)
    }

    /// Save the rack's settings under `name`.
    pub fn save_rack(&self, name: &str, rack: &RackConfig) -> Result<(), String> {
        let text = format::rack_text(rack);
        storage::write(&storage::file(&self.root, RACK, name)?, &text)
    }

    /// The rack saved under `name`.
    pub fn load_rack(&self, name: &str) -> Result<RackConfig, String> {
        let text = storage::read(&storage::file(&self.root, RACK, name)?, name)?;
        format::parse_rack(name, &text)
    }

    /// Remove a preset (an effect id or [`RACK`] for `kind`).
    pub fn delete(&self, kind: &str, name: &str) -> Result<(), String> {
        storage::delete(&self.root, kind, name)
    }

    /// The names saved for `kind` (an effect id or [`RACK`]), sorted.
    pub fn list(&self, kind: &str) -> Result<Vec<String>, String> {
        storage::list(&self.root, kind)
    }
}
