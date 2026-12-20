use wavcraft_core::effects;
use wavcraft_core::presets::Presets;

use super::state::{EffectDialog, fill_missing};

const NO_PRESET_FOLDER: &str = "there is no config folder for presets on this machine";

impl EffectDialog {
    /// Save the current values as the preset named in the menu's text box.
    pub fn save_preset(&mut self, presets: Option<&Presets>) {
        if self.generator {
            self.note = "presets are for effects, not generators".to_string();
            return;
        }
        let Some(presets) = presets else {
            self.note = NO_PRESET_FOLDER.to_string();
            return;
        };
        self.note = match presets.save_effect(self.id(), &self.preset_name, &self.values) {
            Ok(()) => format!("saved {} preset {:?}", self.name(), self.preset_name),
            Err(why) => why,
        };
    }

    /// Load the preset `name` into the dialog. A preset that does not check out leaves the
    /// values as they were and says why in the note.
    pub fn load_preset(&mut self, presets: Option<&Presets>, name: &str) {
        if self.generator {
            self.note = "presets are for effects, not generators".to_string();
            return;
        }
        let Some(presets) = presets else {
            self.note = NO_PRESET_FOLDER.to_string();
            return;
        };
        let loaded = presets
            .load_effect(self.id(), name)
            .map(|v| fill_missing(self.effect(), v))
            .and_then(|values| effects::validate(self.effect(), &values).map(|()| values));
        self.note = match loaded {
            Ok(values) => {
                self.values = values;
                format!("loaded {} preset {name:?}", self.name())
            }
            Err(why) => why,
        };
    }

    /// Delete the preset `name` for this effect.
    pub fn delete_preset(&mut self, presets: Option<&Presets>, name: &str) {
        if self.generator {
            self.note = "presets are for effects, not generators".to_string();
            return;
        }
        let Some(presets) = presets else {
            self.note = NO_PRESET_FOLDER.to_string();
            return;
        };
        self.note = match presets.delete(self.id(), name) {
            Ok(()) => format!("deleted preset {name:?}"),
            Err(why) => why,
        };
    }
}
