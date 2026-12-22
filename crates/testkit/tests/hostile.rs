//! The Linux handheld review's W8 (2026-10-16): a session folder that
//! can't be written is named as such (not as an unreadable file), and hostile WAV headers are
//! refused or opened with a warning, never a panic.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "hostile/headers.rs"]
mod headers;
#[path = "hostile/session_folder.rs"]
mod session_folder;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::DocState;
use wavcraft_core::io::{OpenError, OpenOptions, open};

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a fresh temporary folder named with the process ID and `name`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-hostile-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary folder on drop.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The fmt and data fields of a plain PCM WAV, each settable to a hostile value.
#[derive(Debug, Clone, Copy)]
struct Header {
    channels: u16,
    rate: u32,
    block_align: u16,
    bits: u16,
    /// What the data chunk's size field claims.
    data_declared: u32,
}

impl Header {
    /// A sound header: stereo 16-bit at 48 kHz, data claimed as 1,000 frames.
    fn good() -> Header {
        Header { channels: 2, rate: 48_000, block_align: 4, bits: 16, data_declared: 4_000 }
    }
}

/// A WAV with `h`'s fields and `data_len` bytes of data after the header, whatever it claims.
fn wav(h: Header, data_len: usize) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + data_len as u32).to_le_bytes());
    out.extend(b"WAVE");
    out.extend(b"fmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(h.channels.to_le_bytes());
    out.extend(h.rate.to_le_bytes());
    out.extend(h.rate.wrapping_mul(u32::from(h.block_align)).to_le_bytes());
    out.extend(h.block_align.to_le_bytes());
    out.extend(h.bits.to_le_bytes());
    out.extend(b"data");
    out.extend(h.data_declared.to_le_bytes());
    out.extend((0..data_len).map(|i| (i % 251) as u8));
    out
}

/// Builds `OpenOptions` placing session folders under `root`.
fn opts(root: &Path) -> OpenOptions {
    OpenOptions { sessions_root: Some(root.to_path_buf()), ..OpenOptions::default() }
}

/// Open `path` with session folders in `root`; a panic fails the test with the file's name.
fn open_at(path: &Path, root: &Path) -> Result<DocState, OpenError> {
    catch_unwind(AssertUnwindSafe(|| open(path, &opts(root), &mut |_| {}, &AtomicBool::new(false))))
        .unwrap_or_else(|_| panic!("{}: open panicked", path.display()))
}

/// Write `bytes` as `name` in `dir` and open it.
fn open_bytes(dir: &TempDir, name: &str, bytes: &[u8], root: &Path) -> Result<DocState, OpenError> {
    let path = dir.0.join(name);
    std::fs::write(&path, bytes).unwrap();
    open_at(&path, root)
}

/// The open failed with a decode error whose text holds `needle`.
fn assert_refused(result: Result<DocState, OpenError>, needle: &str, what: &str) {
    match result {
        Err(OpenError::Decode(text)) => assert!(text.contains(needle), "{what}: {text}"),
        Err(other) => panic!("{what}: expected a decode error, got {other:?}"),
        Ok(doc) => panic!("{what}: opened ({} frames at {} Hz) instead of being refused", doc.len_frames(), doc.sample_rate()),
    }
}
