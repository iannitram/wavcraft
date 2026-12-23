//! Everything else: symphonia, set up as `soundcraft-audio-io` sets it up.

mod codec;
mod count;
mod decode;
mod guard;
mod source;

use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use soundcraft_audio_io::{BwfInfo, FileFormat};

use super::{Builder, Job, OpenError, malformed};
use crate::doc::SourceFormat;
use crate::store::Store;

pub(crate) use codec::{format_from_codec, sample_format_of, sym_err};
pub(crate) use count::counted_frames;
use decode::decode_symphonia;
pub(crate) use guard::check_container;
use source::CountingFile;

/// `bwf`: `Some` when a WAV's own parse found its metadata (an ADPCM WAV, say).
pub(super) fn open_symphonia(
    path: &Path,
    ext: Option<&str>,
    detected: FileFormat,
    bwf: Option<Option<BwfInfo>>,
    job: &mut Job<'_>,
    store: &Store,
    src: &mut SourceFormat,
) -> Result<Builder, OpenError> {
    let pos = Arc::new(AtomicU64::new(0));
    let file = File::open(path)?;
    check_container(&file, job.file_len)?;
    let source = CountingFile::new(file, job.file_len, pos.clone());
    let result = catch_unwind(AssertUnwindSafe(|| decode_symphonia(source, &pos, ext, detected, job, store, src)));
    let mut built = result.unwrap_or_else(|_| Err(malformed("decoder failed on malformed input")))?;
    if let Some(bwf) = bwf {
        src.bwf = bwf;
    }
    built.flush()?;
    Ok(built)
}
