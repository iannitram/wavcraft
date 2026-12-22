//! Public save entry points, hook configuration, and format-specific wrappers.

mod formats;
mod hooks;

use std::cell::RefCell;
use std::path::Path;

use crate::doc::DocState;

use super::formats::{ExtraChunk, Part, SampleType, SaveError, SaveFormat, SaveOptions, Slice, Transform};
use super::writer::save_inner;

pub use self::formats::{save_aiff_kind, save_as, save_dither_for, save_dithered, save_format_with, save_mp3, save_vorbis, write_file};
pub(super) use self::hooks::{Hooks, no_hooks};
#[doc(hidden)]
pub use self::hooks::{save_failing_after, save_wav_failing_after, save_wav_rf64_over, write_failing_after};

/// [`save_wav`] with options: metadata on or off, cancel, and the test delay.
pub fn save_wav_with(doc: &DocState, target: &Path, ty: SampleType, opts: &SaveOptions, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    let hooks = Hooks {
        metadata: opts.include_metadata,
        extra: &opts.extra_chunks,
        cancel: opts.cancel,
        block_delay: opts.block_delay,
        dither: opts.dither.map(|d| save_dither_for(doc, ty, d)),
        ..no_hooks()
    };
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), progress, hooks)
}

/// Save `doc` to `target` as a WAV file of `ty` samples, replacing it atomically.
/// `progress` gets 0 to 1 as the samples go out.
pub fn save_wav(doc: &DocState, target: &Path, ty: SampleType, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), progress, no_hooks())
}

/// [`save_wav`] for a [`Slice`] of `doc`: the same temporary file, sync and atomic rename, and a
/// failure leaves no temporary file and the target as it was. The slice's chunks go after the
/// audio, and nothing is recorded for a later copy (the file is not the document's).
pub fn save_slice(
    doc: &DocState,
    slice: &Slice,
    target: &Path,
    ty: SampleType,
    progress: &mut dyn FnMut(f64),
    fail_after: Option<u64>,
) -> Result<(), SaveError> {
    let part = Part { frames: slice.range.clone(), channels: slice.channels.clone() };
    let extra = split_chunks(&slice.markers);
    let hooks = Hooks { fail_after, relocate: false, extra: &extra, source_chunks: false, ..no_hooks() };
    save_inner(doc, target, SaveFormat::Wav, ty, &part, progress, hooks)
}

/// The chunks of a headed chunk list (`id`, little-endian size, body, pad byte when odd); the
/// pad is left out, because the writer adds it.
fn split_chunks(mut bytes: &[u8]) -> Vec<ExtraChunk> {
    let mut out = Vec::new();
    while bytes.len() >= 8 {
        let id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        let end = (8 + size).min(bytes.len());
        out.push(ExtraChunk { id, data: bytes[8..end].to_vec() });
        let next = (end + (size & 1)).min(bytes.len());
        bytes = &bytes[next..];
    }
    out
}

/// [`save_wav`] with a [`Transform`] applied to every chunk as it goes out; still streamed, so the
/// document is never held whole. No metadata is written: the transform changes the channels, so
/// the source's chunks would not describe the file.
pub fn save_wav_transformed(
    doc: &DocState,
    target: &Path,
    ty: SampleType,
    transform: Transform<'_>,
    progress: &mut dyn FnMut(f64),
) -> Result<(), SaveError> {
    // The callback is reborrowed for this save alone: its object lifetime is then the save's own.
    let Transform { channels, apply } = transform;
    let cell = RefCell::new(Transform { channels, apply: &mut *apply });
    let hooks = Hooks { metadata: false, transform: Some(&cell), ..no_hooks() };
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), progress, hooks)
}

/// Save `doc` to `target` in `format` with `ty` samples, replacing it atomically. A failure of
/// any kind removes this save's temporary file and leaves `target` as it was.
pub fn save(doc: &DocState, target: &Path, format: SaveFormat, ty: SampleType, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    save_inner(doc, target, format, ty, &Part::whole(doc), progress, no_hooks())
}
