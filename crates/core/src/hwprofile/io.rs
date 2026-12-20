use std::io;
use std::path::{Path, PathBuf};

use crate::settings::Settings;

use super::hardware::Hardware;
use super::store::{Profile, ProfileStore};

const HW_KEYS: [&str; 6] = ["audio_host", "output_device", "input_device", "buffer_frames", "output_map", "input_map"];

impl ProfileStore {
    pub fn parse(text: &str) -> ProfileStore {
        let mut store = ProfileStore::default();
        let mut cur: Option<(Profile, Settings)> = None;
        let finish = |cur: &mut Option<(Profile, Settings)>, store: &mut ProfileStore| {
            if let Some((mut p, s)) = cur.take() {
                p.hw = Hardware::of(&s);
                store.profiles.push(p);
            }
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(key) = line.strip_prefix("[setup ").and_then(|l| l.strip_suffix(']')) {
                finish(&mut cur, &mut store);
                cur = Some((Profile { key: key.trim().to_string(), label: String::new(), hw: Hardware::default() }, Settings::default()));
            } else if let Some((k, v)) = line.split_once('=') {
                let (k, v) = (k.trim(), v.trim());
                match (&mut cur, k) {
                    (None, "active") => store.active = (!v.is_empty()).then(|| v.to_string()),
                    (Some((p, _)), "devices") => p.label = v.to_string(),
                    (Some((_, s)), k) if HW_KEYS.contains(&k) => {
                        let _ = s.set(k, v);
                    }
                    _ => {}
                }
            }
        }
        finish(&mut cur, &mut store);
        store
    }

    pub fn to_text(&self) -> String {
        let mut out = String::from("# WavCraft audio hardware, kept per device setup (the set of devices on offer). One section per setup.\n");
        out.push_str(&format!("active = {}\n", self.active.as_deref().unwrap_or_default()));
        for p in &self.profiles {
            let mut s = Settings::default();
            p.hw.apply(&mut s);
            out.push_str(&format!("\n[setup {}]\ndevices = {}\n", p.key, p.label));
            for k in HW_KEYS {
                out.push_str(&format!(
                    "{k} = {}\n",
                    if s.get(k).is_ok_and(|v| v == "System default" || v == "Device default") { String::new() } else { s.get(k).unwrap_or_default() }
                ));
            }
        }
        out
    }

    pub fn default_path(settings_path: &Path) -> PathBuf {
        settings_path.with_file_name("audio-profiles.txt")
    }

    pub fn load(path: &Path) -> ProfileStore {
        std::fs::read_to_string(path).map(|t| ProfileStore::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("txt.new");
        std::fs::write(&tmp, self.to_text())?;
        std::fs::rename(&tmp, path)
    }
}
