//! Container dispatch, block flushing, origin tracking, and marker attachment for streamed opens.

use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::doc::{Channel, DocState, SourceFormat};
use crate::io::{
    OpenError, RawSpec, containers, is_aiff, is_wav, malformed, open_aiff, open_symphonia, open_wav, read_aiff_markers, read_wav_markers, write_error,
};
use crate::markers::Markers;
use crate::space::FreeSpaceFn;
use crate::store::Store;

use super::job::Job;

/// Request parameters for streaming a single file into a target store.
pub(super) struct StreamFile<'a> {
    pub(super) path: &'a Path,
    pub(super) file: File,
    pub(super) file_len: u64,
    pub(super) head: Vec<u8>,
    pub(super) store: &'a Store,
    pub(super) free_space: Option<FreeSpaceFn>,
    pub(super) expect_rate: Option<u32>,
    pub(super) raw: Option<&'a RawSpec>,
}

/// Dispatch a file to its container reader or Symphonia fallback, flush blocks, and attach origin and markers.
pub(super) fn stream_file(mut req: StreamFile<'_>, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<DocState, OpenError> {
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
