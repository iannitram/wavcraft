//! General chunked PCM streaming into the session store.

use std::io::{Read, Seek, SeekFrom};

use super::super::{Builder, CHUNK_FRAMES, Job, MAX_SCRATCH_BYTES, OpenError, SourceSamples, store_encoding, unsupported};
use super::decode::{PcmKind, deinterleave};
use super::stream_i16::stream_pcm_i16;
use crate::store::{Encoding, Store};

/// Read `frames` frames of `kind` PCM from `data_start` into the store, a chunk at a time.
pub(in crate::io) fn stream_pcm(
    job: &mut Job<'_>,
    store: &Store,
    data_start: u64,
    frames: u64,
    kind: PcmKind,
    channels: usize,
) -> Result<Builder, OpenError> {
    let encoding = store_encoding(SourceSamples::Pcm { bytes: kind.bytes(), float: matches!(kind, PcmKind::Float { .. }) });
    job.check_space(store, frames, channels, encoding, false)?;

    // 16-bit little-endian signed PCM is stored as I16 blocks whose bytes are the file's bytes:
    // the f32 detour and the exactness check that undoes it are skipped (an i16 divided by 32768
    // round-trips exactly, so the check can only ever pass). Same blocks, same order, same
    // progress, cancel and errors as the general path below.
    if matches!(kind, PcmKind::Int { bytes: 2, big_endian: false, unsigned: false }) && encoding == Encoding::I16 {
        return stream_pcm_i16(job, store, data_start, frames, channels);
    }

    // Check buffer size before allocation
    let block = kind.bytes() * channels;
    let buf_len = CHUNK_FRAMES.checked_mul(block).filter(|n| *n <= MAX_SCRATCH_BYTES).ok_or_else(|| unsupported("too many channels"))?;

    let mut buf = Vec::new();
    buf.try_reserve_exact(buf_len).map_err(|_| OpenError::Io("not enough memory to open this file".into()))?;
    buf.resize(buf_len, 0u8);

    let mut b = Builder::new(store, channels, encoding)?;
    job.file.seek(SeekFrom::Start(data_start))?;
    let mut done = 0u64;
    while done < frames {
        job.check(data_start + done * block as u64)?;
        let n = (frames - done).min(CHUNK_FRAMES as u64) as usize;
        let bytes = buf.get_mut(..n * block).ok_or_else(|| OpenError::Io("chunk buffer".into()))?;
        job.file.read_exact(bytes)?;
        deinterleave(bytes, kind, &mut b.planes);
        b.flush()?;
        done += n as u64;
    }
    Ok(b)
}
