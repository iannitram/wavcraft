//! Theme test suite entry point: palette, metrics, fallback fonts, and UI source scanners.

use egui::{Color32, CornerRadius};
use std::path::PathBuf;

use super::fonts::{read_font_file, system_fallback_groups};
use super::*;

mod contrast;
mod inline_colours;
mod inline_sizes;
mod large_and_fallback;
mod metrics_defaults;
mod palette_and_switching;

/// Sources of the UI, read from disk. Test modules (`tests/`, `*_tests/`, `tests.rs`,
/// `*_tests.rs`) and `src/theme/` are not UI code.
fn ui_sources() -> Vec<(String, String)> {
    let src_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let theme_dir = src_dir.join("theme");
    let mut pending = vec![src_dir];
    let mut out = Vec::new();
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if path != theme_dir && name != "tests" && !name.ends_with("_tests") {
                    pending.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs") && name != "theme.rs" && name != "tests.rs" && !name.ends_with("_tests.rs") {
                out.push((name, std::fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
    out
}
