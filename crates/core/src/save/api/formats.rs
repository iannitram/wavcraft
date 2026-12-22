//! Format-specific, dithered, and partial-document save entry points.

use std::path::Path;

use crate::dither::DitherSettings;
use crate::doc::DocState;
use crate::mp3_options::Mp3Options;

use super::super::formats::{AiffKind, Container, FileKind, Part, SampleType, SaveError, SaveFormat, SaveOptions, VORBIS_QUALITY_RANGE};
use super::super::writer::save_inner;
use super::hooks::{Hooks, no_hooks};

/// Save `doc` to `target` as MP3 (A3.4, A3.13) with `options`: the bitrate, and mono (a stereo
/// document is mixed down to (L+R)/2 as one channel, A3.5). Encoded frames stream directly to the
/// atomic temporary file with O(1) heap memory, patching the Info tag at offset 0 on completion;
/// non-MP3 sample rates are resampled block by block at high quality. More than two channels or
/// an invalid bitrate are refused with [`SaveError::Unsupported`] before any file is made.
pub fn save_mp3(doc: &DocState, target: &Path, options: Mp3Options, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Mp3, SampleType::Float32, &Part::whole(doc), progress, Hooks { mp3: options, ..no_hooks() })
}

/// [`super::save_wav`] for any [`Container`]: the same atomic temporary-file-and-rename, the same streaming.
pub fn save_as(doc: &DocState, target: &Path, container: Container, ty: SampleType, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    let hooks = match container {
        Container::Wav => no_hooks(),
        plain => Hooks { plain: Some(plain), relocate: false, ..no_hooks() },
    };
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), progress, hooks)
}

/// Save `doc` to `target` as Ogg Vorbis at VBR `quality` (-1 to 10; outside that is refused),
/// streamed and replaced atomically like every save.
pub fn save_vorbis(doc: &DocState, target: &Path, quality: f32, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    let (lo, hi) = VORBIS_QUALITY_RANGE;
    if !(lo..=hi).contains(&quality) {
        return Err(SaveError::Unsupported(format!("Vorbis quality is {lo} to {hi}, not {quality}")));
    }
    save_inner(doc, target, SaveFormat::Vorbis, SampleType::Float32, &Part::whole(doc), progress, Hooks { quality, ..no_hooks() })
}

/// [`super::save`] with the AIFF kind chosen (ignored for WAV and FLAC).
pub fn save_aiff_kind(
    doc: &DocState,
    target: &Path,
    format: SaveFormat,
    ty: SampleType,
    aiff: AiffKind,
    progress: &mut dyn FnMut(f64),
) -> Result<(), SaveError> {
    save_inner(doc, target, format, ty, &Part::whole(doc), progress, Hooks { aiff, ..no_hooks() })
}

/// The dither a save at `ty` uses (A4.4): the Save As `choice` when `ty` is lower than the file's
/// own depth, else the document's own, so a save at the file's depth stays bit-identical.
pub fn save_dither_for(doc: &DocState, ty: SampleType, choice: DitherSettings) -> DitherSettings {
    if ty.depth() < SampleType::for_source(doc.source()).depth() { choice } else { doc.source().dither }
}

/// [`save_aiff_kind`] with the Save As dither choice (A4.4), used when `ty` is below the file's depth.
pub fn save_dithered(
    doc: &DocState,
    target: &Path,
    format: SaveFormat,
    ty: SampleType,
    aiff: AiffKind,
    dither: DitherSettings,
    progress: &mut dyn FnMut(f64),
) -> Result<(), SaveError> {
    let hooks = Hooks { aiff, dither: Some(save_dither_for(doc, ty, dither)), ..no_hooks() };
    save_inner(doc, target, format, ty, &Part::whole(doc), progress, hooks)
}

/// [`save_aiff_kind`] with options: metadata on or off (the source's tags and an AIFF's markers),
/// cancel, the test delay and the Save As dither choice. The extra chunks are for WAV only.
pub fn save_format_with(
    doc: &DocState,
    target: &Path,
    format: SaveFormat,
    ty: SampleType,
    aiff: AiffKind,
    opts: &SaveOptions,
    progress: &mut dyn FnMut(f64),
) -> Result<(), SaveError> {
    let hooks = Hooks {
        aiff,
        metadata: opts.include_metadata,
        cancel: opts.cancel,
        block_delay: opts.block_delay,
        dither: opts.dither.map(|d| save_dither_for(doc, ty, d)),
        ..no_hooks()
    };
    save_inner(doc, target, format, ty, &Part::whole(doc), progress, hooks)
}

/// Write a document part without changing the open document's save path.
pub fn write_file(doc: &DocState, target: &Path, kind: FileKind, part: &Part, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    match kind {
        FileKind::Wav(ty) => save_inner(doc, target, SaveFormat::Wav, ty, part, progress, Hooks { relocate: false, ..no_hooks() }),
    }
}
