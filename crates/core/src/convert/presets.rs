//! Built-in and user-saved conversion presets (`convert-presets.txt`).

use std::io;
use std::path::{Path, PathBuf};

use super::settings::ConvertSettings;
use crate::save::SampleType;

/// A named set of conversion settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub name: String,
    pub settings: ConvertSettings,
}

/// The presets that come with WavCraft (named for the job, not for any other program's lists).
pub fn builtin_presets() -> Vec<Preset> {
    let p = |name: &str, rate, channels, bits| Preset {
        name: name.to_string(),
        settings: ConvertSettings { rate: Some(rate), channels: Some(channels), bits: Some(bits), ..ConvertSettings::default() },
    };
    vec![
        p("Disc Stereo 44.1 kHz 16-bit", 44_100, 2, SampleType::Int16),
        p("Video Stereo 48 kHz 24-bit", 48_000, 2, SampleType::Int24),
        p("Voice Mono 22.05 kHz 16-bit", 22_050, 1, SampleType::Int16),
        p("Archive Stereo 96 kHz 32-bit float", 96_000, 2, SampleType::Float32),
    ]
}

/// The user's saved presets, in a text file: one `name | settings` line each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresetFile {
    path: Option<PathBuf>,
    user: Vec<Preset>,
}

impl PresetFile {
    /// `<config dir>/wavcraft/convert-presets.txt`.
    pub fn default_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("wavcraft").join("convert-presets.txt"))
    }

    /// Read `path` (missing or unreadable is an empty list; lines that don't parse are skipped).
    pub fn load(path: Option<PathBuf>) -> PresetFile {
        let mut user = Vec::new();
        if let Some(text) = path.as_deref().and_then(|p| std::fs::read_to_string(p).ok()) {
            for line in text.lines() {
                let Some((name, rest)) = line.split_once('|') else { continue };
                if let (name, Ok(settings)) = (name.trim(), ConvertSettings::parse(rest))
                    && !name.is_empty()
                {
                    user.push(Preset { name: name.to_string(), settings });
                }
            }
        }
        PresetFile { path, user }
    }

    pub fn user(&self) -> &[Preset] {
        &self.user
    }

    /// Built-in presets, then the user's.
    pub fn all(&self) -> Vec<Preset> {
        let mut v = builtin_presets();
        v.extend(self.user.iter().cloned());
        v
    }

    pub fn find(&self, name: &str) -> Option<Preset> {
        self.all().into_iter().find(|p| p.name.eq_ignore_ascii_case(name.trim()))
    }

    /// Save (or replace) the user preset `name`. A built-in name, an empty name or one with `|` or
    /// a line break is refused.
    pub fn save(&mut self, name: &str, settings: ConvertSettings) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.contains(['|', '\n', '\r']) {
            return Err("a preset name can't be empty or hold | or a line break".to_string());
        }
        if builtin_presets().iter().any(|p| p.name.eq_ignore_ascii_case(name)) {
            return Err(format!("{name:?} is a built-in preset; choose another name"));
        }
        self.user.retain(|p| !p.name.eq_ignore_ascii_case(name));
        self.user.push(Preset { name: name.to_string(), settings });
        self.write()
    }

    /// Delete the user preset `name` (built-in ones stay).
    pub fn delete(&mut self, name: &str) -> Result<(), String> {
        let before = self.user.len();
        self.user.retain(|p| !p.name.eq_ignore_ascii_case(name.trim()));
        if self.user.len() == before {
            return Err(format!("no saved preset named {:?} (the built-in ones can't be deleted)", name.trim()));
        }
        self.write()
    }

    fn write(&self) -> Result<(), String> {
        let Some(path) = &self.path else { return Ok(()) };
        let text: String = self.user.iter().map(|p| format!("{} | {}\n", p.name, p.settings.to_text())).collect();
        write_text(path, &text).map_err(|e| format!("could not save the presets to {}: {e}", path.display()))
    }
}

fn write_text(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text)
}
