//! Per-channel block builder and store encoding selection for streamed audio opening.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use soundcraft_audio_io::SampleFormat;

use super::{OpenError, unsupported};
use crate::doc::{Channel, Piece};
use crate::store::{BLOCK_FRAMES, BlockHandle, Encoding, Store, f32_to_i16_exact, f32_to_i24_exact};

/// Frames per chunk read (and per block written).
pub(super) const CHUNK_FRAMES: usize = BLOCK_FRAMES;
/// Maximum memory to allocate for scratch buffers in bytes (1 GiB).
pub(super) const MAX_SCRATCH_BYTES: usize = 1 << 30;

/// The folder session folders are made in (what a person sets), for messages.
pub(super) fn sessions_folder(store: &Store) -> PathBuf {
    store.dir().parent().unwrap_or(store.dir()).to_path_buf()
}

/// A write to the store failed: a full disk (or quota) is [`OpenError::DiskFull`].
pub(super) fn write_error(store: &Store, e: io::Error) -> OpenError {
    match e.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => OpenError::DiskFull { folder: sessions_folder(store) },
        _ => OpenError::Io(format!("writing the session store in {}: {e}", store.dir().display())),
    }
}

/// What open decodes a source as, which decides how its blocks are stored ([`store_encoding`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceSamples {
    /// Read by our own WAV/RF64/AIFF reader: integers (`float: false`) or floats in containers of
    /// `bytes` bytes per sample.
    Pcm { bytes: usize, float: bool },
    /// Decoded by symphonia: `flac` when the codec is FLAC, and the sample format open reports.
    Decoded { flac: bool, sample_format: SampleFormat },
}

/// How a source's blocks are stored: 16-bit containers as [`Encoding::I16`], 24-bit containers
/// (any 17 to 24 valid bits) as [`Encoding::I24`], FLAC of 9 to 16 or 17 to 24 bits likewise,
/// and everything else (8-bit, 32-bit integers, floats, lossy codecs) as [`Encoding::F32`].
///
/// Each block is still checked as it is written: if any sample of it would not read back with
/// the same bits from the integer encoding, that block is written as `F32` instead.
pub fn store_encoding(source: SourceSamples) -> Encoding {
    match source {
        SourceSamples::Pcm { bytes: 2, float: false } => Encoding::I16,
        SourceSamples::Pcm { bytes: 3, float: false } => Encoding::I24,
        SourceSamples::Decoded { flac: true, sample_format: SampleFormat::Int16 } => Encoding::I16,
        SourceSamples::Decoded { flac: true, sample_format: SampleFormat::Int24 } => Encoding::I24,
        _ => Encoding::F32,
    }
}

/// Channels being filled a block at a time.
pub(super) struct Builder {
    pub(super) store: Store,
    pub(super) channels: Vec<Channel>,
    pub(super) planes: Vec<Vec<f32>>,
    /// How blocks are written (a block that doesn't fit it exactly is written as `F32`).
    pub(super) encoding: Encoding,
    pub(super) i16s: Vec<i16>,
    pub(super) i24s: Vec<i32>,
}

impl Builder {
    /// Allocate a `Builder` with per-channel scratch planes after checking the scratch memory cap.
    pub(super) fn new(store: &Store, channels: usize, encoding: Encoding) -> Result<Builder, OpenError> {
        // Check if the memory usage would be excessive
        let estimated_size = channels
            .checked_mul(CHUNK_FRAMES)
            .and_then(|n| n.checked_mul(4)) // 4 bytes per f32 sample
            .ok_or_else(|| unsupported(format!("{channels} channels at once is more than WavCraft opens")))?;

        if estimated_size > MAX_SCRATCH_BYTES {
            return Err(unsupported(format!("{channels} channels at once is more than WavCraft opens")));
        }

        let mut planes = Vec::new();
        for _ in 0..channels {
            let mut v = Vec::new();
            v.try_reserve_exact(CHUNK_FRAMES).map_err(|_| OpenError::Io("not enough memory to open a file with this many channels".into()))?;
            planes.push(v);
        }

        Ok(Builder {
            store: store.clone(),
            channels: (0..channels).map(|_| Channel::new()).collect(),
            planes,
            encoding,
            i16s: Vec::new(),
            i24s: Vec::new(),
        })
    }

    /// Append what the planes hold as one block per channel, and empty them.
    pub(super) fn flush(&mut self) -> Result<(), OpenError> {
        for (plane, ch) in self.planes.iter_mut().zip(self.channels.iter_mut()) {
            if plane.is_empty() {
                continue;
            }
            let block = append_as(&self.store, self.encoding, plane, &mut self.i16s, &mut self.i24s).map_err(|e| write_error(&self.store, e))?;
            if let Some(p) = Piece::whole(block) {
                ch.push(p);
            }
            plane.clear();
        }
        Ok(())
    }

    /// Return `true` once the scratch planes hold at least `CHUNK_FRAMES` samples ready to flush.
    pub(super) fn full(&self) -> bool {
        self.planes.first().is_some_and(|p| p.len() >= CHUNK_FRAMES)
    }
}

/// Append `plane` as one block in `encoding`, or as `F32` if a sample of it has no exact integer
/// in that encoding.
fn append_as(store: &Store, encoding: Encoding, plane: &[f32], i16s: &mut Vec<i16>, i24s: &mut Vec<i32>) -> io::Result<Arc<BlockHandle>> {
    match encoding {
        Encoding::I16 => {
            i16s.clear();
            i16s.extend(plane.iter().map_while(|&x| f32_to_i16_exact(x)));
            if i16s.len() == plane.len() {
                return store.append_i16(i16s);
            }
        }
        Encoding::I24 => {
            i24s.clear();
            i24s.extend(plane.iter().map_while(|&x| f32_to_i24_exact(x)));
            if i24s.len() == plane.len() {
                return store.append_i24(i24s);
            }
        }
        Encoding::F32 => {}
    }
    store.append(plane)
}
