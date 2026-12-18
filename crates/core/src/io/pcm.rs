//! PCM conversion and chunked streaming into the session store, matching `soundcraft-audio-io`'s
//! `pcm::decode_sample`.

use std::io::{self, Read, Seek, SeekFrom};

use super::{Builder, CHUNK_FRAMES, Job, MAX_SCRATCH_BYTES, OpenError, SourceSamples, store_encoding, unsupported, write_error};
use crate::doc::{Channel, Piece};
use crate::store::{Encoding, Store};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PcmKind {
    /// Signed (unsigned for 1-byte WAV) integers in `bytes` bytes, left-justified.
    Int {
        bytes: usize,
        big_endian: bool,
        unsigned: bool,
    },
    Float {
        bytes: usize,
        big_endian: bool,
    },
}

impl PcmKind {
    /// Return the container width in bytes for a single sample of this PCM layout.
    pub(super) fn bytes(self) -> usize {
        match self {
            PcmKind::Int { bytes, .. } | PcmKind::Float { bytes, .. } => bytes,
        }
    }
}

/// One sample from `kind.bytes()` bytes. Integers are left-justified into 32 bits and divided by
/// 2^31 in `f64`, then rounded to `f32` (exact for 8 to 24 bits); non-finite floats become 0.
pub(super) fn decode_sample(s: &[u8], kind: PcmKind) -> f32 {
    match kind {
        PcmKind::Int { bytes, big_endian, unsigned } => {
            if bytes == 0 || bytes > 4 || s.len() < bytes {
                return 0.0;
            }
            let mut acc: u32 = 0;
            for i in 0..bytes {
                let idx = if big_endian { i } else { bytes - 1 - i };
                let mut byte = s.get(idx).copied().unwrap_or(0);
                // Unsigned 8-bit WAV PCM is offset-binary (0..255); flipping the MSB converts to signed two's complement.
                if unsigned && i == 0 {
                    byte ^= 0x80;
                }
                acc = (acc << 8) | u32::from(byte);
            }
            // Left-justify into 32 bits so 8/16/24/32-bit integers share one exact division by 2^31.
            let shifted = acc << (32 - 8 * bytes as u32);
            (f64::from(shifted as i32) / 2_147_483_648.0) as f32
        }
        PcmKind::Float { bytes, big_endian } => {
            let v = match bytes {
                4 => {
                    let Some(a) = s.get(..4).and_then(|x| <[u8; 4]>::try_from(x).ok()) else { return 0.0 };
                    if big_endian { f32::from_be_bytes(a) } else { f32::from_le_bytes(a) }
                }
                8 => {
                    let Some(a) = s.get(..8).and_then(|x| <[u8; 8]>::try_from(x).ok()) else { return 0.0 };
                    (if big_endian { f64::from_be_bytes(a) } else { f64::from_le_bytes(a) }) as f32
                }
                _ => 0.0,
            };
            if v.is_finite() { v } else { 0.0 }
        }
    }
}

/// De-interleave whole frames of `data` onto the end of `planes`.
pub(super) fn deinterleave(data: &[u8], kind: PcmKind, planes: &mut [Vec<f32>]) {
    let bytes = kind.bytes();
    let block = bytes * planes.len();
    if block == 0 {
        return;
    }
    match (kind, planes) {
        // The common cases, written out for speed. Both are exact: a 16- or 24-bit integer
        // divided by a power of two fits an f32, so they equal the general path bit for bit.
        (PcmKind::Int { bytes: 2, big_endian: false, unsigned: false }, [mono]) => {
            mono.extend(data.as_chunks::<2>().0.iter().map(|s| f32::from(i16::from_le_bytes(*s)) / 32_768.0));
        }
        (PcmKind::Int { bytes: 2, big_endian: false, unsigned: false }, [l, r]) => {
            for f in data.as_chunks::<4>().0 {
                l.push(f32::from(i16::from_le_bytes([f[0], f[1]])) / 32_768.0);
                r.push(f32::from(i16::from_le_bytes([f[2], f[3]])) / 32_768.0);
            }
        }
        (PcmKind::Int { bytes: 3, big_endian: false, unsigned: false }, planes) => {
            for f in data.chunks_exact(block) {
                for (p, s) in planes.iter_mut().zip(f.as_chunks::<3>().0) {
                    let v = i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8;
                    p.push(v as f32 / 8_388_608.0);
                }
            }
        }
        (kind, planes) => {
            for f in data.chunks_exact(block) {
                for (p, s) in planes.iter_mut().zip(f.chunks_exact(bytes)) {
                    p.push(decode_sample(s, kind));
                }
            }
        }
    }
}

/// Read `frames` frames of `kind` PCM from `data_start` into the store, a chunk at a time.
pub(super) fn stream_pcm(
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

/// Chunks buffered between the reader and the writer thread.
const WRITER_CHUNKS: usize = 4;

/// One chunk's worth of i16 planes, one per channel, each with room for [`CHUNK_FRAMES`] samples.
fn chunk_planes(channels: usize) -> Result<Vec<Vec<i16>>, OpenError> {
    let mut planes = Vec::new();
    for _ in 0..channels {
        let mut v = Vec::new();
        v.try_reserve_exact(CHUNK_FRAMES).map_err(|_| OpenError::Io("not enough memory to open a file with this many channels".into()))?;
        planes.push(v);
    }
    Ok(planes)
}

/// De-interleave one chunk of 16-bit little-endian samples into `planes`, clearing them first
/// (the common shapes written out for speed, as `deinterleave` does).
fn deinterleave_i16(bytes: &[u8], block: usize, planes: &mut [Vec<i16>]) {
    match planes {
        [mono] => {
            mono.clear();
            mono.extend(bytes.as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s)));
        }
        [l, r] => {
            l.clear();
            r.clear();
            for f in bytes.as_chunks::<4>().0 {
                l.push(i16::from_le_bytes([f[0], f[1]]));
                r.push(i16::from_le_bytes([f[2], f[3]]));
            }
        }
        many => {
            for p in many.iter_mut() {
                p.clear();
            }
            for f in bytes.chunks_exact(block) {
                for (p, s) in many.iter_mut().zip(f.as_chunks::<2>().0) {
                    p.push(i16::from_le_bytes(*s));
                }
            }
        }
    }
}

/// The fast path of [`stream_pcm`] for 16-bit little-endian signed PCM (stored as
/// [`Encoding::I16`]): each chunk's bytes are de-interleaved straight into one `Vec<i16>` per
/// channel, reused across chunks, and appended with the store's i16 append. The f32 planes and
/// the exactness check are skipped: an i16 divided by 32768 round-trips exactly, so what the
/// general path writes is the file's own bytes, which is what this writes — the same blocks in
/// the same order, with the same progress, cancel, space and disk-full behaviour.
///
/// The appends run on a writer thread: the reader converts a chunk into a set of i16 planes,
/// sends it over a bounded channel, and the writer appends each channel in order and sends the
/// planes back on a second channel for reuse (so no chunk allocates). The reader keeps the
/// progress/cancel check, the read and the conversion. The first error wins: a writer error
/// comes back as [`write_error`], and if the reader fails first the writer is stopped and its
/// result dropped.
fn stream_pcm_i16(job: &mut Job<'_>, store: &Store, data_start: u64, frames: u64, channels: usize) -> Result<Builder, OpenError> {
    // Check buffer size before allocation, as the general path does.
    let block = 2 * channels;
    let buf_len = CHUNK_FRAMES.checked_mul(block).filter(|n| *n <= MAX_SCRATCH_BYTES).ok_or_else(|| unsupported("too many channels"))?;

    let mut buf = Vec::new();
    buf.try_reserve_exact(buf_len).map_err(|_| OpenError::Io("not enough memory to open this file".into()))?;
    buf.resize(buf_len, 0u8);

    // The scratch limit the general path's Builder makes, checked before any allocation, so a
    // file with too many channels is refused the same way.
    channels
        .checked_mul(CHUNK_FRAMES)
        .and_then(|n| n.checked_mul(4))
        .filter(|n| *n <= MAX_SCRATCH_BYTES)
        .ok_or_else(|| unsupported(format!("{channels} channels at once is more than WavCraft opens")))?;

    // The pool of plane sets. It holds one more than the channel's capacity, so a full channel
    // (plus the buffer the writer is appending) can never leave the reader without one: the two
    // sides cannot block on each other.
    let mut free = Vec::with_capacity(WRITER_CHUNKS + 1);
    for _ in 0..WRITER_CHUNKS + 1 {
        free.push(chunk_planes(channels)?);
    }

    let (chunk_tx, chunk_rx) = std::sync::mpsc::sync_channel::<Vec<Vec<i16>>>(WRITER_CHUNKS);
    // Room for every set, so handing one back never blocks the writer.
    let (back_tx, back_rx) = std::sync::mpsc::sync_channel::<Vec<Vec<i16>>>(WRITER_CHUNKS + 1);

    job.file.seek(SeekFrom::Start(data_start))?;

    let built = std::thread::scope(|scope| {
        let writer = scope.spawn(move || -> Result<Vec<Channel>, io::Error> {
            let mut built: Vec<Channel> = (0..channels).map(|_| Channel::new()).collect();
            while let Ok(planes) = chunk_rx.recv() {
                for (plane, ch) in planes.iter().zip(built.iter_mut()) {
                    let handle = store.append_i16(plane)?;
                    if let Some(p) = Piece::whole(handle) {
                        ch.push(p);
                    }
                }
                // Hand the planes back for reuse. The reader may be done and gone by now, with
                // chunks still queued: keep writing those, so a failed hand-back is ignored.
                let _ = back_tx.send(planes);
            }
            Ok(built)
        });

        let read = (|| -> Result<(), OpenError> {
            let mut done = 0u64;
            while done < frames {
                job.check(data_start + done * block as u64)?;
                let n = (frames - done).min(CHUNK_FRAMES as u64) as usize;
                let bytes = buf.get_mut(..n * block).ok_or_else(|| OpenError::Io("chunk buffer".into()))?;
                job.file.read_exact(bytes)?;
                let mut planes = match free.pop() {
                    Some(p) => p,
                    None => match back_rx.recv() {
                        Ok(p) => p,
                        // The writer stopped; its error is taken on the join below.
                        Err(_) => return Ok(()),
                    },
                };
                deinterleave_i16(bytes, block, &mut planes);
                if chunk_tx.send(planes).is_err() {
                    // The writer stopped; its error is taken on the join below.
                    return Ok(());
                }
                while let Ok(p) = back_rx.try_recv() {
                    free.push(p);
                }
                done += n as u64;
            }
            Ok(())
        })();

        // The reader is done (or failed): stop the writer and take its result.
        drop(chunk_tx);
        drop(back_rx);
        let writer_result = writer.join();
        match read {
            Err(e) => Err(e),
            Ok(()) => match writer_result {
                Ok(Ok(built)) => Ok(built),
                Ok(Err(e)) => Err(write_error(store, e)),
                Err(_) => Err(OpenError::Io("the writer thread panicked".into())),
            },
        }
    })?;

    // The planes are spent (every chunk appended); the Builder the general path returns holds
    // empty planes too, so this is the same state.
    Ok(Builder { store: store.clone(), channels: built, planes: Vec::new(), encoding: Encoding::I16, i16s: Vec::new(), i24s: Vec::new() })
}
