//! Unit tests for settings bundle export, import, validation, and preference resets.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::settings::Settings;

use super::*;

#[path = "tests/reset_and_keys.rs"]
mod reset_and_keys;
#[path = "tests/round_trip_and_validation.rs"]
mod round_trip_and_validation;

/// Create and return an isolated temporary directory for a bundle test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-bundle-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

/// Write `text` to `dir/name`, creating parent directories as needed.
fn write(dir: &Path, name: &str, text: &str) {
    let p = dir.join(name);
    std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
    std::fs::write(p, text).expect("write");
}
