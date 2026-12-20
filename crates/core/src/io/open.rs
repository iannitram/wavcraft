//! Top-level streamed open entry points, container dispatch, and open job state.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{
    OpenError, RawSpec, containers, is_aiff, is_wav, malformed, open_aiff, open_symphonia, open_wav, read_aiff_markers, read_wav_markers,
    sessions_folder, write_error,
};
use crate::doc::{Channel, DocState, SourceFormat};
use crate::markers::Markers;
use crate::space::{FreeSpaceFn, store_bytes};
use crate::store::{Encoding, Store, StoreOptions};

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

/// How much of the file's start is read to tell its format.
const HEAD_BYTES: u64 = 1 << 16;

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

pub(super) struct Job<'a> {
    pub(super) file: &'a mut File,
    pub(super) file_len: u64,
    pub(super) progress: &'a mut dyn FnMut(f64),
    pub(super) cancel: &'a AtomicBool,
    pub(super) free_space: FreeSpaceFn,
    /// Open Append: the only sample rate the file may have.
    pub(super) expect_rate: Option<u32>,
}

impl Job<'_> {
    /// Refuse a file whose rate is not the one an append needs.
    pub(super) fn check_expected_rate(&self, rate: u32) -> Result<(), OpenError> {
        match self.expect_rate {
            Some(expected) if expected != rate => Err(OpenError::RateMismatch { file: rate, expected }),
            _ => Ok(()),
        }
    }

    /// Abort with `OpenError::Cancelled` if cancelled; otherwise report fractional byte progress at `at`.
    pub(super) fn check(&mut self, at: u64) -> Result<(), OpenError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(OpenError::Cancelled);
        }
        (self.progress)(at as f64 / self.file_len.max(1) as f64);
        Ok(())
    }

    /// Refuse to go on if the disk holding `store` has less room than `frames` frames of
    /// `channels` channels need. An unknown free space passes.
    pub(super) fn check_space(&self, store: &Store, frames: u64, channels: usize, encoding: Encoding, estimated: bool) -> Result<(), OpenError> {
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
    pub(super) fn read_at(&mut self, offset: u64, len: u64) -> io::Result<Vec<u8>> {
        self.file.seek(SeekFrom::Start(offset))?;
        let mut out = Vec::new();
        (&mut *self.file).take(len).read_to_end(&mut out)?;
        Ok(out)
    }
}
