//! Byte-counting `MediaSource` wrapper for reporting symphonia read progress.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use symphonia::core::io::MediaSource;

/// The file, counting how far symphonia has read it.
pub(super) struct CountingFile {
    file: File,
    len: u64,
    pos: Arc<AtomicU64>,
}

impl CountingFile {
    /// Wrap `file` with its known byte length and a shared read-position counter.
    pub(super) fn new(file: File, len: u64, pos: Arc<AtomicU64>) -> Self {
        Self { file, len, pos }
    }
}

impl Read for CountingFile {
    /// Read bytes from the underlying file and advance the shared byte-position counter.
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read(buf)?;
        self.pos.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

impl Seek for CountingFile {
    /// Seek the underlying file and synchronize the shared byte-position counter.
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = self.file.seek(to)?;
        self.pos.store(at, Ordering::Relaxed);
        Ok(at)
    }
}

impl MediaSource for CountingFile {
    /// Report that the backing filesystem file supports seeking.
    fn is_seekable(&self) -> bool {
        true
    }

    /// Return the total byte length of the backing file.
    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}
