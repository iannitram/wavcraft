//! Top-level streamed open entry points and options.

mod job;
mod stream;

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use self::stream::{StreamFile, stream_file};
use super::{OpenError, RawSpec};
use crate::doc::DocState;
use crate::space::FreeSpaceFn;
use crate::store::{Store, StoreOptions};

pub(super) use self::job::Job;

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
