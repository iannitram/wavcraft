//! Streamed open: a file goes into a new session store a chunk at a time, never whole into RAM.
//!
//! - **WAV / BWF / RF64** (PCM 8/16/24/32-bit, float 32/64, `WAVE_FORMAT_EXTENSIBLE`) and
//!   **AIFF / AIFF-C** (`NONE`, `twos`, `sowt`, `fl32`, `fl64`): our own chunk parser, then the
//!   data in 64 K-frame chunks, converted to `f32` exactly as `soundcraft-audio-io` converts
//!   (its decoder is the reference; a test compares every sample of every kit file), one block
//!   per channel per chunk.
//! - **Everything else** (MP3, FLAC, Ogg, AAC/ALAC, CAF, ADPCM WAV, …): `symphonia`, packet by
//!   packet, set up as `audio-io` sets it up, so both decode alike.
//!
//! The rules of the chunk parser follow `audio-io`'s on purpose (the same lenient reading of
//! truncated files, a data size of 0, RF64's `ds64`), so a file opens to the same samples either
//! way. What was wrong with a file that still opened is listed in
//! [`SourceFormat::warnings`](crate::doc::SourceFormat).

pub mod channel_mask;

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use soundcraft_audio_io::{FileFormat, SampleFormat};

mod aiff;
mod containers;
mod pcm;
mod symphonia;
mod wav;

pub use containers::{RAW_MAX_CHANNELS, RAW_MAX_RATE_HZ, RawEncoding, RawSpec};

pub(crate) use aiff::{extended_to_f64, is_aiff};
use aiff::{open_aiff, read_aiff_markers};
use pcm::{PcmKind, stream_pcm};
use symphonia::open_symphonia;
pub(crate) use symphonia::{format_from_codec, sample_format_of, sym_err};
pub(crate) use wav::{Fmt, WAVE_FORMAT_IEEE_FLOAT, WAVE_FORMAT_PCM, be_u16, be_u32, fixed_str, is_wav, le_u32, le_u64, parse_fmt, tag};
use wav::{open_wav, read_wav_markers};

use crate::doc::{Channel, DocState, Piece, SourceFormat};
use crate::markers::Markers;
use crate::settings::HOW_TO_CHANGE;
use crate::space::{FreeSpaceFn, format_bytes, store_bytes};
use crate::store::{BLOCK_FRAMES, BlockHandle, Encoding, Store, StoreOptions, f32_to_i16_exact, f32_to_i24_exact};

/// Why a file could not be opened.
#[derive(Debug, Clone, PartialEq)]
pub enum OpenError {
    /// Reading the file (or writing the session store) failed.
    Io(String),
    /// The bytes are not audio we can decode.
    Decode(String),
    /// The file decoded to no audio at all.
    Empty,
    /// The cancel flag was set. The session folder is gone.
    Cancelled,
    /// Checked before writing: the disk holding the session folder `folder` has `free` bytes,
    /// and the store needs about `needed` (`estimated`: guessed from a compressed file's size).
    /// Nothing was written.
    NoSpace { needed: u64, free: u64, folder: PathBuf, estimated: bool },
    /// The disk holding the session folder `folder` filled up while the store was written. The
    /// partial session is gone.
    DiskFull { folder: PathBuf },
    /// The session folder `folder` (the one session folders are made in) could not be made or
    /// written to (`reason`, the system's words). Nothing was read past the file's start.
    SessionFolder { folder: PathBuf, reason: String },
    /// An append (f57): the file's sample rate is not the one the document has. Nothing was written.
    RateMismatch { file: u32, expected: u32 },
}

impl std::fmt::Display for OpenError {
    /// Format a user-facing description of why the audio file could not be opened.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Io(e) => write!(f, "cannot read the file: {e}"),
            OpenError::Decode(e) => write!(f, "cannot decode the file: {e}"),
            OpenError::Empty => write!(f, "the file holds no audio"),
            OpenError::Cancelled => write!(f, "opening was cancelled"),
            OpenError::NoSpace { needed, free, folder, estimated } => write!(
                f,
                "not enough disk space to open it: it needs about {}{} in the session folder {}, and that disk has {} free. \
                 Free some space there, or choose another session folder ({}).",
                format_bytes(*needed),
                if *estimated { " (estimated from the file's size)" } else { "" },
                folder.display(),
                format_bytes(*free),
                HOW_TO_CHANGE
            ),
            OpenError::DiskFull { folder } => write!(
                f,
                "the disk holding the session folder {} filled up while opening it; nothing was kept. \
                 Free some space there, or choose another session folder ({}).",
                folder.display(),
                HOW_TO_CHANGE
            ),
            OpenError::SessionFolder { folder, reason } => write!(
                f,
                "the session folder {} can't be written to ({reason}), so the file was not opened. \
                 Choose another session folder ({}).",
                folder.display(),
                HOW_TO_CHANGE
            ),
            OpenError::RateMismatch { file, expected } => {
                write!(f, "its sample rate is {file} Hz and the document's is {expected} Hz; convert one of them first")
            }
        }
    }
}

impl std::error::Error for OpenError {}

impl From<io::Error> for OpenError {
    /// Wrap a raw filesystem I/O error as `OpenError::Io`.
    fn from(e: io::Error) -> Self {
        OpenError::Io(e.to_string())
    }
}

/// Build an `OpenError::Decode` for structurally invalid or corrupted audio data.
pub(crate) fn malformed(what: impl std::fmt::Display) -> OpenError {
    OpenError::Decode(format!("malformed audio: {what}"))
}

/// Build an `OpenError::Decode` for a valid audio format or feature WavCraft does not support.
pub(crate) fn unsupported(what: impl std::fmt::Display) -> OpenError {
    OpenError::Decode(format!("unsupported audio: {what}"))
}

/// Refuses a file of `format` with more channels than WavCraft opens. Called as soon as the
/// header gives the count, before any buffer is reserved for the channels.
fn check_channel_count(format: &str, channels: usize) -> Result<(), OpenError> {
    if channels > crate::channels::MAX_CHANNELS {
        return Err(unsupported(format!("{format} with {channels} channels (at most {} are supported)", crate::channels::MAX_CHANNELS)));
    }
    Ok(())
}

/// The highest sample rate a file may declare (Hz). 768 kHz is the top of what converters and
/// DXD work use; a header above it is damaged or hostile, and is refused before anything is
/// written (the README's rule: numbers from a file are checked before use).
pub const MAX_SAMPLE_RATE_HZ: u32 = 768_000;

/// Refuse a sample rate of 0 or above [`MAX_SAMPLE_RATE_HZ`]; `what` names the file's kind.
pub(crate) fn check_rate(rate: u32, what: &str) -> Result<(), OpenError> {
    if rate == 0 {
        return Err(malformed(format!("{what} declares a zero sample rate")));
    }
    if rate > MAX_SAMPLE_RATE_HZ {
        return Err(malformed(format!("{what} declares a sample rate of {rate} Hz; WavCraft opens up to {MAX_SAMPLE_RATE_HZ} Hz")));
    }
    Ok(())
}

/// The warning for a sample size under 8 bits (`bits`), which is read as whole bytes: the WAV and
/// AIFF formats store every sample left-justified in whole bytes, so the low bits are padding.
/// Sizes of 9 bits or more that aren't whole bytes (12- or 20-bit recorders) are stored the same
/// way and are not warned about.
fn small_sample_warning(bits: u16) -> Option<String> {
    (bits < 8).then(|| format!("the header gives {bits} bits per sample; read as 8-bit samples, the whole byte each is stored in"))
}

/// Where the session store goes and how it is set up.
#[derive(Debug, Clone, Default)]
pub struct OpenOptions {
    /// The folder new session folders are made in (the local app data folder's `wavcraft/sessions`
    /// when `None`).
    pub sessions_root: Option<PathBuf>,
    pub store: StoreOptions,
    /// How free space is measured before writing ([`space::free_space`](crate::space::free_space)
    /// when `None`; tests pass their own). When it returns `None` the check is skipped.
    pub free_space: Option<FreeSpaceFn>,
    /// Stream the file into this existing store instead of making a new session (Insert > Audio
    /// from File: the inserted audio then shares the open document's store, with no copy).
    /// `sessions_root` is not used then. A cancelled or failed open leaves the store alone; the
    /// blocks it had written are freed when the dropped pieces release them.
    pub into_store: Option<Store>,
    /// The folder for saved waveform overviews ([`crate::peakcache`]); `None` leaves the cache
    /// off. Used by [`Document::open_in`](crate::Document::open_in).
    pub peak_cache: Option<PathBuf>,
}

/// Frames per chunk read (and per block written).
const CHUNK_FRAMES: usize = BLOCK_FRAMES;
/// How much of the file's start is read to tell its format.
const HEAD_BYTES: u64 = 1 << 16;
/// Maximum memory to allocate for scratch buffers in bytes (1 GiB).
const MAX_SCRATCH_BYTES: usize = 1 << 30;

/// Open `path` into a new session store. `progress` gets the fraction of the file read so far
/// (0 to 1), now and then. If `cancel` becomes true, opening stops, the store and its folder are
/// removed, and the result is [`OpenError::Cancelled`].
///
/// Before the first sample is written, the store's size is estimated
/// ([`space::store_bytes`](crate::space::store_bytes)) and checked against the free space on
/// the session folder's disk: too little gives [`OpenError::NoSpace`]. A disk that fills up
/// anyway gives [`OpenError::DiskFull`]. Either way the session folder is removed.
pub fn open(path: &Path, opts: &OpenOptions, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<DocState, OpenError> {
    open_inner(path, opts, None, progress, cancel)
}

/// File > Import > Raw Data: open the headerless `path` as `spec` says, streamed into a new
/// session store exactly like [`open`] (same space check, cancel and progress).
pub fn open_raw(path: &Path, spec: &RawSpec, opts: &OpenOptions, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<DocState, OpenError> {
    open_inner(path, opts, Some(spec), progress, cancel)
}

/// Open `path` (headered or headerless `raw`), create or reuse the session store, and stream audio into it.
fn open_inner(
    path: &Path,
    opts: &OpenOptions,
    raw: Option<&RawSpec>,
    progress: &mut dyn FnMut(f64),
    cancel: &AtomicBool,
) -> Result<DocState, OpenError> {
    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();
    let mut head = Vec::new();
    (&mut file).take(HEAD_BYTES).read_to_end(&mut head)?;

    // The file was read above, so an error from here on is the session folder's, not the file's.
    let store = match &opts.into_store {
        Some(store) => store.clone(),
        None => {
            let root = opts.sessions_root.clone().unwrap_or_else(crate::store::default_sessions_root);
            Store::create_session(Some(root.as_path()), opts.store.clone())
                .map_err(|e| OpenError::SessionFolder { folder: root.clone(), reason: e.to_string() })?
        }
    };
    stream_file(StreamFile { path, file, file_len, head, store: &store, free_space: opts.free_space, expect_rate: None, raw }, progress, cancel)
}

/// Open `path` into an existing store (f57, Open Append): its blocks are written to `store`, next
/// to the document's own, and the returned state holds only the file's audio. The file's sample
/// rate must be `expect_rate` ([`OpenError::RateMismatch`], before any sample is written). On an
/// error the store is left as it was, apart from blocks no step refers to.
pub fn open_into(
    path: &Path,
    store: &Store,
    expect_rate: u32,
    free_space: Option<FreeSpaceFn>,
    progress: &mut dyn FnMut(f64),
    cancel: &AtomicBool,
) -> Result<DocState, OpenError> {
    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();
    let mut head = Vec::new();
    (&mut file).take(HEAD_BYTES).read_to_end(&mut head)?;
    stream_file(StreamFile { path, file, file_len, head, store, free_space, expect_rate: Some(expect_rate), raw: None }, progress, cancel)
}

struct StreamFile<'a> {
    path: &'a Path,
    file: File,
    file_len: u64,
    head: Vec<u8>,
    store: &'a Store,
    free_space: Option<FreeSpaceFn>,
    expect_rate: Option<u32>,
    raw: Option<&'a RawSpec>,
}

/// Dispatch a file to its container reader or Symphonia fallback, flush blocks, and attach origin and markers.
fn stream_file(mut req: StreamFile<'_>, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<DocState, OpenError> {
    let ext = req.path.extension().and_then(|e| e.to_str());
    let mut src = SourceFormat::synthetic(0, 0);
    src.path = req.path.to_path_buf();
    let free_space = req.free_space.unwrap_or(crate::space::free_space);
    let mut job = Job { file: &mut req.file, file_len: req.file_len, progress, cancel, free_space, expect_rate: req.expect_rate };
    // Raw PCM (main's `raw` spec) is never a WAV, so no `cue `/`LIST` chunks are read from it.
    let is_wav_file = req.raw.is_none() && is_wav(&req.head);
    let is_aiff_file = req.raw.is_none() && !is_wav_file && is_aiff(&req.head);
    let built = if let Some(spec) = req.raw {
        containers::open_raw(&mut job, req.store, &mut src, spec)
    } else if is_wav_file {
        open_wav(&mut job, req.store, &mut src)
    } else if is_aiff_file {
        open_aiff(&mut job, req.store, &mut src)
    } else if containers::is_w64(&req.head) {
        containers::open_w64(&mut job, req.store, &mut src)
    } else if containers::is_caf(&req.head) {
        containers::open_caf(&mut job, req.store, &mut src)
    } else if containers::is_au(&req.head) {
        containers::open_au(&mut job, req.store, &mut src)
    } else {
        let detected = soundcraft_audio_io::detect_format(&req.head, ext);
        drop(req.head);
        open_symphonia(req.path, ext, detected, None, &mut job, req.store, &mut src)
    }?;
    if cancel.load(Ordering::Relaxed) {
        return Err(OpenError::Cancelled);
    }
    if built.channels.is_empty() || built.channels.iter().all(Channel::is_empty) || src.sample_rate == 0 {
        return Err(OpenError::Empty);
    }
    // The last writes may still sit in the store's buffer: a full disk shows up here too.
    req.store.flush().map_err(|e| write_error(req.store, e))?;
    (job.progress)(1.0);
    for w in &src.warnings {
        log::warn!("{}: {w}", req.path.display());
    }
    let rate = src.sample_rate;
    if let Some(first) = built.channels.first() {
        let mut at = 0u64;
        let mut origin = Vec::new();
        for p in first.pieces() {
            origin.push((p.block().block().id, at));
            at += u64::from(p.len());
        }
        src.origin = Arc::new(origin);
    }
    let frames = built.channels.first().map_or(0, Channel::len);
    let markers = if is_wav_file {
        read_wav_markers(&mut job, &src, frames)
    } else if is_aiff_file {
        read_aiff_markers(&mut job, &src, frames)
    } else {
        Markers::new()
    };
    DocState::new(req.store.clone(), built.channels, rate, src)
        .map(|d| if markers.is_empty() { d } else { d.with_markers(Arc::new(markers)) })
        .map_err(|e| malformed(e.to_string()))
}

struct Job<'a> {
    file: &'a mut File,
    file_len: u64,
    progress: &'a mut dyn FnMut(f64),
    cancel: &'a AtomicBool,
    free_space: FreeSpaceFn,
    /// Open Append: the only sample rate the file may have.
    expect_rate: Option<u32>,
}

impl Job<'_> {
    /// Refuse a file whose rate is not the one an append needs.
    fn check_expected_rate(&self, rate: u32) -> Result<(), OpenError> {
        match self.expect_rate {
            Some(expected) if expected != rate => Err(OpenError::RateMismatch { file: rate, expected }),
            _ => Ok(()),
        }
    }

    /// Abort with `OpenError::Cancelled` if cancelled; otherwise report fractional byte progress at `at`.
    fn check(&mut self, at: u64) -> Result<(), OpenError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(OpenError::Cancelled);
        }
        (self.progress)(at as f64 / self.file_len.max(1) as f64);
        Ok(())
    }

    /// Refuse to go on if the disk holding `store` has less room than `frames` frames of
    /// `channels` channels need. An unknown free space passes.
    fn check_space(&self, store: &Store, frames: u64, channels: usize, encoding: Encoding, estimated: bool) -> Result<(), OpenError> {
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
    fn read_at(&mut self, offset: u64, len: u64) -> io::Result<Vec<u8>> {
        self.file.seek(SeekFrom::Start(offset))?;
        let mut out = Vec::new();
        (&mut *self.file).take(len).read_to_end(&mut out)?;
        Ok(out)
    }
}

/// The folder session folders are made in (what a person sets), for messages.
fn sessions_folder(store: &Store) -> PathBuf {
    store.dir().parent().unwrap_or(store.dir()).to_path_buf()
}

/// A write to the store failed: a full disk (or quota) is [`OpenError::DiskFull`].
fn write_error(store: &Store, e: io::Error) -> OpenError {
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
struct Builder {
    store: Store,
    channels: Vec<Channel>,
    planes: Vec<Vec<f32>>,
    /// How blocks are written (a block that doesn't fit it exactly is written as `F32`).
    encoding: Encoding,
    i16s: Vec<i16>,
    i24s: Vec<i32>,
}

impl Builder {
    /// Allocate a `Builder` with per-channel scratch planes after checking the scratch memory cap.
    fn new(store: &Store, channels: usize, encoding: Encoding) -> Result<Builder, OpenError> {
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
    fn flush(&mut self) -> Result<(), OpenError> {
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
    fn full(&self) -> bool {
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::AtomicBool;

    use super::pcm::{decode_sample, deinterleave};
    use super::{Encoding, OpenError, OpenOptions, PcmKind, SampleFormat, SourceSamples, open, store_encoding};
    use crate::store::StoreOptions;

    const FULL: &[u8] = include_bytes!("../../tests/fixtures/q367-full.flac");
    const TRUNCATED: &[u8] = include_bytes!("../../tests/fixtures/q367-truncated.flac");

    /// A folder in the system's temp directory, removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir().join(format!("wavcraft-io-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::create_dir_all(&dir);
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Opens `bytes` as a FLAC file; returns its frame count and warnings.
    fn open_flac(name: &str, bytes: &[u8]) -> (u64, Vec<String>) {
        let t = TempDir::new(name);
        let path = t.0.join("input.flac");
        assert!(std::fs::write(&path, bytes).is_ok());
        let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
        let result = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false));
        assert!(result.is_ok());
        match result {
            Ok(doc) => (doc.len_frames(), doc.source().warnings.clone()),
            Err(_) => (0, Vec::new()),
        }
    }

    /// Opens `bytes` as a PCM WAV file; returns its frame count and warnings.
    fn open_wav(name: &str, bytes: &[u8]) -> (u64, Vec<String>) {
        let t = TempDir::new(name);
        let path = t.0.join("input.wav");
        assert!(std::fs::write(&path, bytes).is_ok());
        let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
        let result = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false));
        assert!(result.is_ok());
        match result {
            Ok(doc) => (doc.len_frames(), doc.source().warnings.clone()),
            Err(_) => (0, Vec::new()),
        }
    }

    /// A 16-bit PCM WAV with `frames` frames of `channels` channels of deterministic samples,
    /// including the extremes, and the same samples as f32 the general path decodes them to.
    fn wav16(channels: usize, frames: usize) -> (Vec<u8>, Vec<Vec<f32>>) {
        let mut data = Vec::new();
        let mut want = vec![Vec::new(); channels];
        for f in 0..frames {
            for (c, w) in want.iter_mut().enumerate() {
                let v: i16 = match (f + c) % 7 {
                    0 => i16::MIN,
                    1 => i16::MAX,
                    _ => ((f * 31 + c * 977) % 65_536) as u16 as i16,
                };
                data.extend_from_slice(&v.to_le_bytes());
                w.push(decode_sample(&v.to_le_bytes(), PcmKind::Int { bytes: 2, big_endian: false, unsigned: false }));
            }
        }
        let align = (channels * 2) as u16;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&(channels as u16).to_le_bytes());
        b.extend_from_slice(&48_000u32.to_le_bytes());
        b.extend_from_slice(&(48_000 * u32::from(align)).to_le_bytes());
        b.extend_from_slice(&align.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(&data);
        (b, want)
    }

    #[test]
    fn sixteen_bit_wav_opens_with_the_same_samples_bit_for_bit() {
        // More than two chunks and a partial last one, for mono, stereo and three channels (the
        // general shape).
        for channels in [1usize, 2, 3] {
            let frames = 2 * super::CHUNK_FRAMES + 12_345;
            let (bytes, want) = wav16(channels, frames);
            let t = TempDir::new(&format!("wav16-{channels}"));
            let path = t.0.join("input.wav");
            assert!(std::fs::write(&path, &bytes).is_ok());
            let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
            let doc = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)).expect("opens");
            assert_eq!(doc.len_frames(), frames as u64);
            for (ch, w) in want.iter().enumerate() {
                let mut got = vec![0.0f32; frames];
                assert_eq!(doc.read(ch, 0, &mut got).expect("reads"), frames);
                assert!(got.iter().zip(w).all(|(a, b)| a.to_bits() == b.to_bits()), "{channels} channels, channel {ch}");
            }
        }
    }

    /// The blocks the general path (f32 planes, `deinterleave`, `Builder::flush`) makes for a
    /// 16-bit WAV's data: per channel, each piece's (length, offset, block frames, encoding).
    fn general_path_blocks(bytes: &[u8], channels: usize, frames: usize) -> Vec<Vec<(u32, u32, u32, Encoding)>> {
        let t = TempDir::new(&format!("wav16-ref-{channels}"));
        let store = crate::store::Store::create(&t.0.join("store")).expect("store");
        let kind = PcmKind::Int { bytes: 2, big_endian: false, unsigned: false };
        let mut b = super::Builder::new(&store, channels, Encoding::I16).expect("builder");
        let data = &bytes[44..];
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(super::CHUNK_FRAMES);
            deinterleave(&data[done * 2 * channels..(done + n) * 2 * channels], kind, &mut b.planes);
            b.flush().expect("flush");
            done += n;
        }
        b.channels
            .iter()
            .map(|c| c.pieces().iter().map(|p| (p.len(), p.offset(), p.block().block().frames, p.block().block().encoding)).collect())
            .collect()
    }

    #[test]
    fn sixteen_bit_wav_blocks_match_the_general_path_piece_for_piece() {
        for channels in [1usize, 2, 3] {
            let frames = 2 * super::CHUNK_FRAMES + 12_345;
            let (bytes, _) = wav16(channels, frames);
            let t = TempDir::new(&format!("wav16-blocks-{channels}"));
            let path = t.0.join("input.wav");
            assert!(std::fs::write(&path, &bytes).is_ok());
            let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
            let doc = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)).expect("opens");
            let want = general_path_blocks(&bytes, channels, frames);
            assert_eq!(doc.channels().len(), channels);
            for (ch, w) in want.iter().enumerate() {
                let got: Vec<_> =
                    doc.channels()[ch].pieces().iter().map(|p| (p.len(), p.offset(), p.block().block().frames, p.block().block().encoding)).collect();
                assert_eq!(&got, w, "{channels} channels, channel {ch}: block lengths, offsets or encodings differ");
                assert_eq!(got.len(), 3, "two full chunks and a partial one");
                assert!(got.iter().all(|g| g.3 == Encoding::I16));
            }
        }
    }

    #[test]
    fn sixteen_bit_wav_write_error_reaches_the_caller() {
        // A store whose size limit is passed on the second chunk: the writer thread's append
        // fails, and the caller still sees it as the disk-full error it was.
        let channels = 2;
        let frames = 2 * super::CHUNK_FRAMES + 12_345;
        let (bytes, _) = wav16(channels, frames);
        let t = TempDir::new("wav16-diskfull");
        let path = t.0.join("input.wav");
        assert!(std::fs::write(&path, &bytes).is_ok());
        let one_chunk = (super::CHUNK_FRAMES * channels * 2) as u64;
        let store = StoreOptions { max_bytes: Some(one_chunk + 1), ..StoreOptions::default() };
        let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), store, ..OpenOptions::default() };
        let err = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)).expect_err("the store's size limit");
        assert!(matches!(err, OpenError::DiskFull { .. }), "got {err:?}");
    }

    #[test]
    fn sixteen_bit_wav_cancel_reaches_the_caller() {
        // The cancel flag is set between chunks, once the writer thread has work: the caller
        // still sees a cancelled open, with the thread stopped.
        let channels = 2;
        let frames = 2 * super::CHUNK_FRAMES + 12_345;
        let (bytes, _) = wav16(channels, frames);
        let t = TempDir::new("wav16-cancel");
        let path = t.0.join("input.wav");
        assert!(std::fs::write(&path, &bytes).is_ok());
        let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
        let cancel = AtomicBool::new(false);
        let mut checks = 0u32;
        let err = open(
            &path,
            &opts,
            &mut |_| {
                checks += 1;
                if checks >= 2 {
                    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            },
            &cancel,
        )
        .expect_err("cancelled");
        assert_eq!(err, OpenError::Cancelled);
    }

    #[test]
    fn the_channel_limit_is_32_and_names_the_count() {
        assert!(super::check_channel_count("WAV", 32).is_ok());
        let e = super::check_channel_count("WAV", 33).unwrap_err();
        assert!(e.to_string().contains("33 channels"), "{e}");
    }

    #[test]
    fn q367_truncated_flac_warns_and_opens_fewer_frames() {
        let (frames, warnings) = open_flac("truncated", TRUNCATED);
        assert!(warnings.iter().any(|w| w.contains("truncated")), "warnings: {warnings:?}");
        assert!(frames > 0);
        assert!(frames < 44100, "frames: {frames}");
        // Complete frames decoded by the flac CLI (independent decoder).
        assert_eq!(frames, 16384);
    }

    #[test]
    fn q367_intact_flac_opens_fully_without_truncation_warning() {
        let (frames, warnings) = open_flac("intact", FULL);
        assert_eq!(frames, 44100);
        assert!(!warnings.iter().any(|w| w.contains("truncated")), "warnings: {warnings:?}");
    }

    #[test]
    fn q367_non_flac_count_mismatch_does_not_warn() {
        let channels = 2u16;
        let bits = 16u16;
        let sample_rate = 44_100u32;
        let block_align = channels * (bits / 8);
        let samples = vec![0u8; 32];
        let expected_data_len = samples.len() as u32 * 2;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + expected_data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * u32::from(block_align)).to_le_bytes());
        bytes.extend_from_slice(&block_align.to_le_bytes());
        bytes.extend_from_slice(&bits.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&expected_data_len.to_le_bytes());
        bytes.extend_from_slice(&samples);

        let actual_frames = samples.len() / usize::from(block_align);
        let (frames, warnings) = open_wav("non-flac-count-mismatch", &bytes);
        assert_eq!(frames, actual_frames as u64);
        assert!(!warnings.iter().any(|w| w.contains("truncated")), "warnings: {warnings:?}");
    }

    /// Test 2's table: which encoding each kind of source is stored in.
    #[test]
    fn each_source_gets_its_encoding() {
        use Encoding::*;
        use SampleFormat as S;
        let pcm = |bytes, float| SourceSamples::Pcm { bytes, float };
        let dec = |flac, sample_format| SourceSamples::Decoded { flac, sample_format };
        let table = [
            (pcm(1, false), F32, "8-bit WAV"),
            (pcm(2, false), I16, "16-bit WAV/AIFF (and 9 to 16 valid bits)"),
            (pcm(3, false), I24, "24-bit WAV/AIFF/RF64 (and 17 to 24 valid bits, e.g. 20)"),
            (pcm(4, false), F32, "32-bit integer"),
            (pcm(4, true), F32, "32-bit float"),
            (pcm(8, true), F32, "64-bit float"),
            (dec(true, S::Int8), F32, "8-bit FLAC"),
            (dec(true, S::Int16), I16, "16-bit FLAC"),
            (dec(true, S::Int24), I24, "24-bit FLAC"),
            (dec(true, S::Int32), F32, "32-bit FLAC"),
            (dec(false, S::Compressed), F32, "MP3, AAC, Vorbis, ADPCM"),
            (dec(false, S::Int16), F32, "16-bit ALAC or other symphonia PCM"),
            (dec(false, S::Float32), F32, "float through symphonia"),
        ];
        for (source, want, what) in table {
            assert_eq!(store_encoding(source), want, "{what}");
        }
    }
}
