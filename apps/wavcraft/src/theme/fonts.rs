use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Maximum size of a single OS fallback font file we read into memory (64 MiB).
const MAX_FALLBACK_FONT_BYTES: u64 = 64 * 1024 * 1024;

/// Candidate groups of OS fallback fonts (M3.11): at most one existing readable font is loaded per
/// group (general Latin/Cyrillic/Greek first, then CJK), never bundled in the repository.
pub(super) fn system_fallback_groups() -> Vec<Vec<PathBuf>> {
    #[cfg(target_os = "windows")]
    {
        let root = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let fonts = root.join("Fonts");
        vec![
            vec![fonts.join("segoeui.ttf"), fonts.join("arial.ttf")],
            vec![fonts.join("YuGothR.ttc"), fonts.join("YuGothM.ttc"), fonts.join("msyh.ttc"), fonts.join("malgun.ttf"), fonts.join("meiryo.ttc")],
        ]
    }
    #[cfg(target_os = "macos")]
    {
        vec![
            vec![PathBuf::from("/System/Library/Fonts/SFNS.ttf"), PathBuf::from("/System/Library/Fonts/Helvetica.ttc")],
            vec![
                PathBuf::from("/System/Library/Fonts/PingFang.ttc"),
                PathBuf::from("/System/Library/Fonts/Hiragino Sans GB.ttc"),
                PathBuf::from("/System/Library/Fonts/Supplemental/Arial Unicode.ttf"),
            ],
        ]
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        vec![
            vec![
                PathBuf::from("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
                PathBuf::from("/usr/share/fonts/noto/NotoSans-Regular.ttf"),
                PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
                PathBuf::from("/usr/share/fonts/TTF/DejaVuSans.ttf"),
            ],
            vec![
                PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
                PathBuf::from("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc"),
                PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.otf"),
                PathBuf::from("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc"),
            ],
        ]
    }
}

/// Read one font file from disk if it exists, is non-empty and fits within [`MAX_FALLBACK_FONT_BYTES`].
pub(super) fn read_font_file(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_FALLBACK_FONT_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 12 {
        return None;
    }
    // Check OpenType / TrueType / TTC header magic so malformed files are skipped cleanly.
    let magic = &bytes[..4];
    let valid = matches!(magic, b"\x00\x01\x00\x00" | b"OTTO" | b"true" | b"typ1" | b"ttcf");
    valid.then_some(bytes)
}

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
