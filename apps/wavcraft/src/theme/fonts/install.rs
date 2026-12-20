use std::path::PathBuf;
use std::sync::Arc;

use super::candidates::system_fallback_groups;
use super::loader::read_font_file;

/// Build egui `FontDefinitions` keeping bundled default fonts first and appending each readable
/// fallback font from `candidates` to both `Proportional` and `Monospace` fallback chains.
pub fn build_font_definitions_with_fallbacks(candidates: &[PathBuf]) -> (egui::FontDefinitions, usize) {
    let mut defs = egui::FontDefinitions::default();
    let mut loaded = 0usize;
    for path in candidates {
        let Some(bytes) = read_font_file(path) else { continue };
        let key = format!("wavcraft_sys_fallback_{loaded}");
        defs.font_data.insert(key.clone(), Arc::new(egui::FontData::from_owned(bytes)));
        defs.families.entry(egui::FontFamily::Proportional).or_default().push(key.clone());
        defs.families.entry(egui::FontFamily::Monospace).or_default().push(key);
        loaded += 1;
    }
    (defs, loaded)
}

/// Load available system fallback fonts from `candidates` into `ctx` (keeping bundled fonts intact).
/// Returns how many fallback fonts were attached.
pub fn install_system_fallback_fonts_from(ctx: &egui::Context, candidates: &[PathBuf]) -> usize {
    let (defs, loaded) = build_font_definitions_with_fallbacks(candidates);
    if loaded > 0 {
        ctx.set_fonts(defs);
    }
    loaded
}

/// Load OS system fallback fonts lazily into egui's `FontDefinitions` at startup (M3.11) so CJK,
/// Cyrillic, Greek and accented filenames, markers and multilingual transcripts render legibly.
/// Missing or unreadable system font paths degrade cleanly with egui's bundled fonts intact.
pub fn install_system_fallback_fonts(ctx: &egui::Context) -> usize {
    let mut chosen = Vec::new();
    for group in system_fallback_groups() {
        if let Some(found) = group.into_iter().find(|p| p.is_file()) {
            chosen.push(found);
        }
    }
    let loaded = install_system_fallback_fonts_from(ctx, &chosen);
    if loaded > 0 {
        log::info!(target: "wavcraft", "loaded {loaded} system fallback font(s)");
    }
    loaded
}
