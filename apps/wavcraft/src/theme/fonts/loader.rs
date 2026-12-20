use std::path::Path;

/// Maximum size of a single OS fallback font file we read into memory (64 MiB).
const MAX_FALLBACK_FONT_BYTES: u64 = 64 * 1024 * 1024;

/// Read one font file from disk if it exists, is non-empty and fits within [`MAX_FALLBACK_FONT_BYTES`].
pub(in crate::theme) fn read_font_file(path: &Path) -> Option<Vec<u8>> {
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
