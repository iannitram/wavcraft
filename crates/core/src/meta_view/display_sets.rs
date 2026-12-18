//! Named metadata display sets and their text-file persistence.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Named sets of field keys, the keys now shown, and the set last loaded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisplaySets {
    pub sets: BTreeMap<String, Vec<String>>,
    /// `None`: every field is shown.
    pub shown: Option<Vec<String>>,
    pub active: Option<String>,
}

fn check_name(name: &str) -> Result<&str, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("a set needs a name".to_string());
    }
    if n.contains(['\t', '\n', '\r']) {
        return Err("a set name cannot hold a tab or a line break".to_string());
    }
    Ok(n)
}

impl DisplaySets {
    pub fn default_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("wavcraft").join("metadata-sets.txt"))
    }

    /// Whether `key` is shown now.
    pub fn is_shown(&self, key: &str) -> bool {
        self.shown.as_ref().is_none_or(|s| s.iter().any(|k| k == key))
    }

    /// Show exactly `keys` (`None`: all).
    pub fn show_only(&mut self, keys: Option<Vec<String>>) {
        self.shown = keys;
        self.active = None;
    }

    /// Save the fields shown now (all of `all_keys` when none were chosen) under `name`.
    pub fn save(&mut self, name: &str, all_keys: &[String]) -> Result<(), String> {
        let n = check_name(name)?.to_string();
        let keys = self.shown.clone().unwrap_or_else(|| all_keys.to_vec());
        self.sets.insert(n.clone(), keys);
        self.active = Some(n);
        Ok(())
    }

    pub fn load(&mut self, name: &str) -> Result<(), String> {
        let n = check_name(name)?;
        let keys = self.sets.get(n).ok_or_else(|| format!("no set named {n:?}"))?.clone();
        self.shown = Some(keys);
        self.active = Some(n.to_string());
        Ok(())
    }

    pub fn delete(&mut self, name: &str) -> Result<(), String> {
        let n = check_name(name)?;
        self.sets.remove(n).ok_or_else(|| format!("no set named {n:?}"))?;
        if self.active.as_deref() == Some(n) {
            self.active = None;
        }
        Ok(())
    }

    /// The file's text: `set<TAB>name<TAB>key,key`, `shown<TAB>key,key`, `active<TAB>name`.
    pub fn to_text(&self) -> String {
        let mut s = String::from("# WavCraft metadata display sets\n");
        for (n, k) in &self.sets {
            s.push_str(&format!("set\t{n}\t{}\n", k.join(",")));
        }
        if let Some(k) = &self.shown {
            s.push_str(&format!("shown\t{}\n", k.join(",")));
        }
        if let Some(a) = &self.active {
            s.push_str(&format!("active\t{a}\n"));
        }
        s
    }

    pub fn parse(text: &str) -> DisplaySets {
        let mut d = DisplaySets::default();
        let keys = |s: &str| s.split(',').filter(|k| !k.is_empty()).map(str::to_string).collect::<Vec<_>>();
        for line in text.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            match parts.as_slice() {
                ["set", n, k] if !n.is_empty() => {
                    d.sets.insert((*n).to_string(), keys(k));
                }
                ["shown", k] => d.shown = Some(keys(k)),
                ["active", n] if !n.is_empty() => d.active = Some((*n).to_string()),
                _ => {}
            }
        }
        d
    }

    /// Read `path`; a missing or unreadable file gives the empty state.
    pub fn load_file(path: &Path) -> DisplaySets {
        match std::fs::read_to_string(path) {
            Ok(t) => DisplaySets::parse(&t),
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    log::warn!("could not read the metadata sets {}: {e}", path.display());
                }
                DisplaySets::default()
            }
        }
    }

    pub fn save_file(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_text())
    }
}
