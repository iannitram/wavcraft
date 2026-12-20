//! Shared streamed-open job handle carrying cancellation, progress, rate, and space checks.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::io::{OpenError, sessions_folder};
use crate::space::{FreeSpaceFn, store_bytes};
use crate::store::{Encoding, Store};

/// Mutable context shared across container readers during a single streamed open.
pub(in crate::io) struct Job<'a> {
    pub(in crate::io) file: &'a mut File,
    pub(in crate::io) file_len: u64,
    pub(in crate::io) progress: &'a mut dyn FnMut(f64),
    pub(in crate::io) cancel: &'a AtomicBool,
    pub(in crate::io) free_space: FreeSpaceFn,
    /// Open Append: the only sample rate the file may have.
    pub(in crate::io) expect_rate: Option<u32>,
}

impl Job<'_> {
    /// Refuse a file whose rate is not the one an append needs.
    pub(in crate::io) fn check_expected_rate(&self, rate: u32) -> Result<(), OpenError> {
        match self.expect_rate {
            Some(expected) if expected != rate => Err(OpenError::RateMismatch { file: rate, expected }),
            _ => Ok(()),
        }
    }

    /// Abort with `OpenError::Cancelled` if cancelled; otherwise report fractional byte progress at `at`.
    pub(in crate::io) fn check(&mut self, at: u64) -> Result<(), OpenError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(OpenError::Cancelled);
        }
        (self.progress)(at as f64 / self.file_len.max(1) as f64);
        Ok(())
    }

    /// Refuse to go on if the disk holding `store` has less room than `frames` frames of
    /// `channels` channels need. An unknown free space passes.
    pub(in crate::io) fn check_space(
        &self,
        store: &Store,
        frames: u64,
        channels: usize,
        encoding: Encoding,
        estimated: bool,
    ) -> Result<(), OpenError> {
        let needed = store_bytes(frames, channels as u64, encoding.width());
        match (self.free_space)(store.dir()) {
            Some(free) if free < needed => Err(OpenError::NoSpace { needed, free, folder: sessions_folder(store), estimated }),
            Some(_) => Ok(()),
            None => {
                log::warn!("free space on {} unknown; opening without checking it", store.dir().display());
                Ok(())
            }
        }
    }

    /// Up to `len` bytes at `offset` (fewer at the end of the file).
    pub(in crate::io) fn read_at(&mut self, offset: u64, len: u64) -> io::Result<Vec<u8>> {
        self.file.seek(SeekFrom::Start(offset))?;
        let mut out = Vec::new();
        (&mut *self.file).take(len).read_to_end(&mut out)?;
        Ok(out)
    }
}
