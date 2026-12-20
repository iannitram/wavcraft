//! Incremental 32-bit float WAV take writer and crash-safe header reader.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use super::PATCH_EVERY;

/// A take file being written. The header is a complete 32-bit float WAV header from the first
/// byte; its sizes are patched and synced as audio arrives.
pub struct TakeWriter {
    pub(in crate::mtrecord) file: File,
    channels: usize,
    rate: u32,
    frames: u64,
    since_patch: u64,
}

const HEADER: u64 = 44;

impl TakeWriter {
    /// Create a new take file at `path` with an initial 32-bit float WAV header and sync it.
    pub fn create(path: &Path, channels: usize, rate: u32) -> std::io::Result<TakeWriter> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut file = std::fs::OpenOptions::new().write(true).read(true).create_new(true).open(path)?;
        let ch = u16::try_from(channels).map_err(|_| std::io::Error::other("too many channels"))?;
        let mut h = Vec::with_capacity(44);
        h.extend_from_slice(b"RIFF");
        h.extend_from_slice(&36u32.to_le_bytes());
        h.extend_from_slice(b"WAVEfmt ");
        h.extend_from_slice(&16u32.to_le_bytes());
        h.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
        h.extend_from_slice(&ch.to_le_bytes());
        h.extend_from_slice(&rate.to_le_bytes());
        h.extend_from_slice(&(rate * u32::from(ch) * 4).to_le_bytes());
        h.extend_from_slice(&(ch * 4).to_le_bytes());
        h.extend_from_slice(&32u16.to_le_bytes());
        h.extend_from_slice(b"data");
        h.extend_from_slice(&0u32.to_le_bytes());
        file.write_all(&h)?;
        file.sync_data()?;
        Ok(TakeWriter { file, channels, rate, frames: 0, since_patch: 0 })
    }

    /// Return how many frames have been written to this take file so far.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Append planar blocks (one slice per channel, equal lengths).
    pub fn write(&mut self, planar: &[Vec<f32>]) -> std::io::Result<()> {
        let n = planar.first().map_or(0, Vec::len);
        let mut buf = Vec::with_capacity(n * self.channels * 4);
        for i in 0..n {
            for ch in planar {
                buf.extend_from_slice(&ch.get(i).copied().unwrap_or(0.0).to_le_bytes());
            }
        }
        self.file.write_all(&buf)?;
        self.frames += n as u64;
        self.since_patch += n as u64;
        if self.since_patch as f64 >= PATCH_EVERY * f64::from(self.rate) {
            self.patch()?;
        }
        Ok(())
    }

    /// Patch the RIFF and `data` chunk sizes in the WAV header and sync the file.
    fn patch(&mut self) -> std::io::Result<()> {
        let data = (self.frames * self.channels as u64 * 4).min(u64::from(u32::MAX - 36)) as u32;
        self.file.seek(SeekFrom::Start(4))?;
        self.file.write_all(&(36 + data).to_le_bytes())?;
        self.file.seek(SeekFrom::Start(HEADER - 4))?;
        self.file.write_all(&data.to_le_bytes())?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.sync_data()?;
        self.since_patch = 0;
        Ok(())
    }

    /// Patch the final header sizes, sync the file, and return total frames written.
    pub fn finish(mut self) -> std::io::Result<u64> {
        self.patch()?;
        Ok(self.frames)
    }
}

/// Read a take file's header the way a crashed one is read: the frames its data size claims,
/// capped by what the file holds. `None` when it is not a WAV this module wrote.
pub fn readable_frames(path: &Path) -> Option<(usize, u32, u64)> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut h = [0u8; 44];
    f.read_exact(&mut h).ok()?;
    if &h[0..4] != b"RIFF" || &h[8..16] != b"WAVEfmt " || &h[36..40] != b"data" {
        return None;
    }
    let ch = usize::from(u16::from_le_bytes([h[22], h[23]]));
    let rate = u32::from_le_bytes([h[24], h[25], h[26], h[27]]);
    let data = u64::from(u32::from_le_bytes([h[40], h[41], h[42], h[43]])).min(len.saturating_sub(HEADER));
    Some((ch, rate, data / (ch.max(1) as u64 * 4)))
}
