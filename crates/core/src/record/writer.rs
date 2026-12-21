//! Crash-safe WAV take writer with periodic header sync.

mod naming;

use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub use naming::{MARKER_SUFFIX, marker_path, take_stem};
use naming::{Marker, make_marker};

use super::format::{HEADER_BYTES, RecFormat};

/// A WAV file's sizes are 32-bit: a take stops here (about 4 GB, 8 hours of 48 kHz 24-bit mono).
pub const MAX_DATA_BYTES: u64 = 4_000_000_000;

/// The take's file: a WAV header that is valid after every call to [`TakeWriter::update_header`].
pub struct TakeWriter {
    file: File,
    path: PathBuf,
    fmt: RecFormat,
    data_bytes: u64,
    /// The data size the header on disk holds now.
    header_bytes: u64,
    scratch: Vec<u8>,
    /// The marker beside the take, held (locked) until the take is finished cleanly.
    marker: Option<Marker>,
}

impl TakeWriter {
    /// Make `path` (never over an existing file) with a valid, empty header, synced.
    pub fn create(path: &Path, fmt: RecFormat) -> io::Result<TakeWriter> {
        let fmt = fmt.validate().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let mut file = std::fs::OpenOptions::new().write(true).read(true).create_new(true).open(path)?;
        file.write_all(&fmt.header(0))?;
        file.sync_all()?;
        let marker = make_marker(path, fmt);
        Ok(TakeWriter { file, path: path.to_path_buf(), fmt, data_bytes: 0, header_bytes: 0, scratch: Vec::new(), marker })
    }

    /// The take is finished and its header final: remove the marker. Without this call (a crash)
    /// the marker stays and the next start-up offers the take for recovery. Never fails the take.
    pub fn finish_clean(&mut self) {
        if let Some(m) = self.marker.take() {
            drop(m.file);
            if let Err(e) = std::fs::remove_file(&m.path) {
                log::warn!(target: "wavcraft", "recording: cannot remove {}: {e}", m.path.display());
            }
        }
    }

    /// Path to the take's WAV file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Recording format of this take.
    pub fn format(&self) -> RecFormat {
        self.fmt
    }

    /// Frames written so far (whether or not the header has caught up).
    pub fn frames(&self) -> u64 {
        self.data_bytes / self.fmt.block_align()
    }

    /// Bytes the file holds now (header and data).
    pub fn file_bytes(&self) -> u64 {
        HEADER_BYTES + self.data_bytes
    }

    /// Append interleaved frames. Stops short (and says so) at [`MAX_DATA_BYTES`].
    pub fn write_frames(&mut self, samples: &[f32]) -> io::Result<()> {
        let width = usize::from(self.fmt.bits / 8);
        let room = (MAX_DATA_BYTES.saturating_sub(self.data_bytes) / self.fmt.block_align()) as usize * usize::from(self.fmt.channels);
        let samples = &samples[..samples.len().min(room)];
        self.scratch.clear();
        for &s in samples {
            let s = if s.is_nan() { 0.0 } else { s };
            match self.fmt.bits {
                16 => self.scratch.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()),
                24 => self.scratch.extend_from_slice(&((s.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32).to_le_bytes()[..3]),
                _ => self.scratch.extend_from_slice(&s.to_le_bytes()),
            }
        }
        debug_assert_eq!(self.scratch.len(), samples.len() * width);
        self.file.write_all(&self.scratch)?;
        self.data_bytes += self.scratch.len() as u64;
        if self.data_bytes >= MAX_DATA_BYTES {
            return Err(io::Error::other("the take reached the 4 GB limit of a WAV file"));
        }
        Ok(())
    }

    /// Rewrite the header's sizes to match the data on disk, then sync. After this returns, a
    /// kill loses nothing written so far.
    pub fn update_header(&mut self) -> io::Result<()> {
        self.file.sync_data()?;
        let whole = self.data_bytes - self.data_bytes % self.fmt.block_align();
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&self.fmt.header(whole))?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.sync_all()?;
        self.header_bytes = whole;
        Ok(())
    }

    /// The data size the header holds on disk.
    pub fn header_data_bytes(&self) -> u64 {
        self.header_bytes
    }
}

/// Make a new take in `dir` (made if missing) named `Take YYYY-MM-DD HH.MM.SS.wav` (UTC), with
/// ` (2)`, ` (3)`... if that name exists. Never overwrites.
pub fn create_take(dir: &Path, fmt: RecFormat, unix_secs: u64) -> io::Result<TakeWriter> {
    std::fs::create_dir_all(dir)?;
    let stem = take_stem(unix_secs);
    for n in 1..1000 {
        let name = if n == 1 { format!("{stem}.wav") } else { format!("{stem} ({n}).wav") };
        match TakeWriter::create(&dir.join(name), fmt) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            other => return other,
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "a thousand takes with this name exist"))
}
