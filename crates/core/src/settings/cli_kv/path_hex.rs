//! Native-path byte and hex codecs for session folders that plain text cannot hold.

#[cfg(windows)]
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Whether a session folder path must be written as hex: it isn't text (not valid Unicode), or
/// its text has a control character (a newline would end the line) or a leading or trailing space
/// (a plain value is trimmed when read).
pub(super) fn needs_hex(path: &Path) -> bool {
    match path.to_str() {
        None => true,
        Some(s) => s.chars().any(char::is_control) || s.starts_with(char::is_whitespace) || s.ends_with(char::is_whitespace),
    }
}

/// The path's bytes as the OS holds them: the raw bytes on Unix, UTF-16 little-endian on Windows.
pub(super) fn path_to_native(path: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        path.as_os_str().encode_wide().flat_map(u16::to_le_bytes).collect()
    }
    #[cfg(not(any(unix, windows)))]
    {
        path.to_string_lossy().as_bytes().to_vec()
    }
}

/// The inverse of [`path_to_native`]. `None` for bytes that are no path (empty, or an odd count on Windows).
pub(super) fn path_from_native(bytes: &[u8]) -> Option<PathBuf> {
    if bytes.is_empty() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Some(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        if !bytes.len().is_multiple_of(2) {
            return None;
        }
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        Some(PathBuf::from(OsString::from_wide(&units)))
    }
    #[cfg(not(any(unix, windows)))]
    {
        String::from_utf8(bytes.to_vec()).ok().map(PathBuf::from)
    }
}

/// Lowercase hex of `bytes`, two digits each.
pub(super) fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The bytes of a hex string (either case). `None` for an odd length or a non-hex digit.
pub(super) fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    text.as_bytes().chunks(2).map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()).collect()
}
