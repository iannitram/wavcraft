//! Streaming speech model downloads with SHA-256 verification and cancellation.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::verify;

/// One model file to download and verify.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadEntry {
    pub name: &'static str,
    pub url: String,
    pub sha256: &'static str,
}

/// How long to wait for a connection, and for each read, before giving up. The read timeout
/// bounds how long a stalled server can delay a cancel.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Download an entry to `folder`, publishing it only after its SHA-256 matches.
///
/// The response is streamed to a temporary file beside the destination. Cancellation, network
/// errors, and a bad hash remove that temporary file and never leave a partial destination.
/// An existing destination is replaced by the verified file.
///
/// `progress` receives fractions in 0..=1 as bytes arrive, then 1.0 on success. When the server
/// sends no usable `Content-Length` the total is unknown, so no intermediate progress is
/// reported and only the final 1.0 arrives.
///
/// `cancel` is checked before each read. The read timeout applies to each read, not to the
/// whole download, so a slow but live server never times out; a stalled one delays a cancel by
/// at most one read timeout, and cancel takes effect between reads.
pub fn download(entry: &DownloadEntry, folder: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> io::Result<PathBuf> {
    if cancel.load(Ordering::Relaxed) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "model download cancelled"));
    }
    let name_path = Path::new(entry.name);
    if entry.name.is_empty() || name_path.components().count() != 1 || name_path.file_name().and_then(|name| name.to_str()) != Some(entry.name) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "model file name must be a single path component"));
    }
    std::fs::create_dir_all(folder)?;
    let destination = folder.join(entry.name);
    let temporary = folder.join(format!(".{}.{}.part", entry.name, crate::random::hex(16)?));
    let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;

    let result = (|| {
        let response = ureq::AgentBuilder::new()
            .timeout_connect(CONNECT_TIMEOUT)
            .timeout_read(READ_TIMEOUT)
            .build()
            .get(&entry.url)
            .call()
            .map_err(io::Error::other)?;
        let total = response.header("Content-Length").and_then(|length| length.parse::<u64>().ok());
        let mut reader = response.into_reader();
        let mut buffer = [0u8; 64 * 1024];
        let mut downloaded = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "model download cancelled"));
            }
            let count = reader.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            output.write_all(&buffer[..count])?;
            downloaded = downloaded.saturating_add(count as u64);
            if let Some(total) = total.filter(|total| *total > 0) {
                progress((downloaded as f64 / total as f64).clamp(0.0, 1.0));
            }
        }
        output.sync_all()?;
        drop(output);
        verify(&temporary, entry.sha256)?;
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "model download cancelled"));
        }
        std::fs::rename(&temporary, &destination)?;
        progress(1.0);
        Ok(destination.clone())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}
