//! Low-level byte-slice readers and fixed-width string decoder for RIFF/WAV chunks.

/// Read a 4-byte ASCII chunk identifier (FourCC) starting at `pos`, or `None` if out of bounds.
pub(crate) fn tag(b: &[u8], pos: usize) -> Option<[u8; 4]> {
    b.get(pos..pos.checked_add(4)?)?.try_into().ok()
}

/// Read a little-endian `u16` at byte offset `pos`, or `None` if out of bounds.
pub(super) fn le_u16(b: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(pos..pos.checked_add(2)?)?.try_into().ok()?))
}

/// Read a little-endian `u32` at byte offset `pos`, or `None` if out of bounds.
pub(crate) fn le_u32(b: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(pos..pos.checked_add(4)?)?.try_into().ok()?))
}

/// Read a little-endian `u64` at byte offset `pos`, or `None` if out of bounds.
pub(crate) fn le_u64(b: &[u8], pos: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(pos..pos.checked_add(8)?)?.try_into().ok()?))
}

/// Read a big-endian `u16` at byte offset `pos`, or `None` if out of bounds.
pub(crate) fn be_u16(b: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(pos..pos.checked_add(2)?)?.try_into().ok()?))
}

/// Read a big-endian `u32` at byte offset `pos`, or `None` if out of bounds.
pub(crate) fn be_u32(b: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(pos..pos.checked_add(4)?)?.try_into().ok()?))
}

/// Decode a NUL-terminated or space-padded fixed-width UTF-8/ASCII metadata field.
pub(crate) fn fixed_str(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(b.get(..end).unwrap_or_default()).trim_end().to_string()
}
