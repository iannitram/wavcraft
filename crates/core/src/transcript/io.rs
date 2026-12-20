//! Atomic sidecar persistence beside the audio file.

use std::ffi::OsString;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::types::{Transcript, bad};

/// The largest sidecar [`load_beside`] reads: 64 MiB, hundreds of hours of words.
pub const MAX_SIDECAR_BYTES: u64 = 64 << 20;

/// The sidecar of `audio`: the same folder, its file name with `.transcript.json` added
/// (`episode.wav` gives `episode.wav.transcript.json`).
pub fn sidecar_path(audio: &Path) -> PathBuf {
    let mut name = audio.file_name().map(OsString::from).unwrap_or_default();
    name.push(".transcript.json");
    audio.with_file_name(name)
}

/// Write `transcript` as the sidecar of `audio`, atomically (a temporary file renamed over the
/// old one, [`crate::save::write_file_atomic`]). A transcript [`Transcript::check`] refuses is
/// not written.
pub fn save_beside(audio: &Path, transcript: &Transcript) -> io::Result<()> {
    transcript.check()?;
    crate::save::write_file_atomic(&sidecar_path(audio), transcript.to_json().as_bytes(), false)
}

/// Read the sidecar of `audio`. `Ok(None)` when there is none; an error when it exists but
/// cannot be read, is larger than [`MAX_SIDECAR_BYTES`], or is not a valid transcript.
pub fn load_beside(audio: &Path) -> io::Result<Option<Transcript>> {
    let path = sidecar_path(audio);
    let file = match std::fs::File::open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut text = String::new();
    file.take(MAX_SIDECAR_BYTES + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_SIDECAR_BYTES {
        return Err(bad(format!("{} is larger than {MAX_SIDECAR_BYTES} bytes", path.display())));
    }
    Transcript::from_json(&text).map(Some)
}
