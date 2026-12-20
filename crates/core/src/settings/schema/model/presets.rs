//! Named appearance preset management on [`Settings`].

use super::Settings;
use crate::appearance::{self, Preset};

impl Settings {
    /// Insert or replace an appearance preset, respecting `MAX_PRESETS`.
    pub(in crate::settings) fn store_preset(&mut self, p: Preset) {
        match self.presets.iter_mut().find(|q| q.name == p.name) {
            Some(q) => *q = p,
            None => {
                if self.presets.len() < appearance::MAX_PRESETS {
                    self.presets.push(p);
                }
            }
        }
    }

    /// The saved appearance presets' names, in the order saved.
    pub fn preset_names(&self) -> Vec<String> {
        self.presets.iter().map(|p| p.name.clone()).collect()
    }

    /// Save the current colours, palette, brightness and contrast as preset `name` (replacing one of that name).
    pub fn save_preset(&mut self, name: &str) -> Result<(), String> {
        let name = appearance::check_name(name)?;
        if self.presets.len() >= appearance::MAX_PRESETS && !self.presets.iter().any(|p| p.name == name) {
            return Err(format!("at most {} presets; delete one first", appearance::MAX_PRESETS));
        }
        let p = Preset { name, colors: self.colors, spec_palette: self.spec_palette, brightness: self.ui_brightness, contrast: self.ui_contrast };
        self.store_preset(p);
        Ok(())
    }

    /// Make preset `name` the current appearance.
    pub fn load_preset(&mut self, name: &str) -> Result<(), String> {
        let p = self.presets.iter().find(|p| p.name == name.trim()).ok_or_else(|| format!("no preset named {:?}", name.trim()))?.clone();
        self.colors = p.colors;
        self.spec_palette = p.spec_palette;
        self.ui_brightness = p.brightness;
        self.ui_contrast = p.contrast;
        Ok(())
    }

    /// Delete preset `name`.
    pub fn delete_preset(&mut self, name: &str) -> Result<(), String> {
        let at = self.presets.iter().position(|p| p.name == name.trim()).ok_or_else(|| format!("no preset named {:?}", name.trim()))?;
        self.presets.remove(at);
        Ok(())
    }
}
