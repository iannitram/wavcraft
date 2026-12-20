//! Public save entry points, `Hooks` configuration, and test hook wrappers.

use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::dither::DitherSettings;
use crate::doc::DocState;
use crate::mp3_options::Mp3Options;

use super::formats::{
    AiffKind, Container, ExtraChunk, FileKind, Part, SampleType, SaveError, SaveFormat, SaveOptions, Slice, Transform, VORBIS_DEFAULT_QUALITY,
    VORBIS_QUALITY_RANGE,
};
use super::writer::save_inner;

/// How one save runs. `fail_after` stops with an I/O error after some frames (tests: a save that
/// dies halfway must leave the target whole); `rf64_over` is the RIFF size above which a WAV
/// becomes RF64 (4 GiB; tests lower it); `aiff` is the AIFF kind; `relocate` records where the
/// source's chunks landed, which only a whole-document WAV save may do; `quality` is the Ogg
/// Vorbis VBR quality (-1 to 10).
#[derive(Clone, Copy)]
pub(super) struct Hooks<'a> {
    pub(super) fail_after: Option<u64>,
    pub(super) rf64_over: u64,
    pub(super) aiff: AiffKind,
    pub(super) relocate: bool,
    pub(super) quality: f32,
    /// The Wave64, CAF or AU layout to write instead of `format` (`None`: `format` as it is).
    pub(super) plain: Option<Container>,
    /// Whether the save writes the metadata (A262): off, the file holds only the format chunks and `data`,
    /// and no chunk of the source is copied.
    pub(super) metadata: bool,
    /// The chunks written after `data` when `metadata` is set.
    pub(super) extra: &'a [ExtraChunk],
    /// Whether a whole-document WAV save copies the source's chunks and the document's markers
    /// (`plan_chunks`). Off for a [`Slice`]: its file holds only `data` and the slice's own chunks.
    pub(super) source_chunks: bool,
    /// Set from another thread to stop the save (A263).
    pub(super) cancel: Option<&'a AtomicBool>,
    /// Test only: wait this long after each 64 K-frame block.
    pub(super) block_delay: Duration,
    /// The batch runner's per-chunk change (`None` for every other save): the samples written are
    /// the transform's `channels`, not the document's.
    pub(super) transform: Option<&'a RefCell<Transform<'a>>>,
    /// MP3 only (A3.4): the bitrate and mono choices; the defaults for every other format.
    pub(super) mp3: Mp3Options,
    /// The Save As dither choice (A4.4), already resolved with [`save_dither_for`]; `None`: the document's own.
    pub(super) dither: Option<DitherSettings>,
}

pub(super) fn no_hooks<'a>() -> Hooks<'a> {
    Hooks {
        fail_after: None,
        rf64_over: u32::MAX as u64,
        aiff: AiffKind::Aiff,
        relocate: true,
        quality: VORBIS_DEFAULT_QUALITY,
        plain: None,
        metadata: true,
        extra: &[],
        source_chunks: true,
        cancel: None,
        block_delay: Duration::ZERO,
        transform: None,
        mp3: Mp3Options::default(),
        dither: None,
    }
}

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

/// Save `doc` to `target` as MP3 (A3.4, A3.13) with `options`: the bitrate, and mono (a stereo
/// document is mixed down to (L+R)/2 as one channel, A3.5). Encoded frames stream directly to the
/// atomic temporary file with O(1) heap memory, patching the Info tag at offset 0 on completion;
/// non-MP3 sample rates are resampled block by block at high quality. More than two channels or
/// an invalid bitrate are refused with [`SaveError::Unsupported`] before any file is made.
pub fn save_mp3(doc: &DocState, target: &Path, options: Mp3Options, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Mp3, SampleType::Float32, &Part::whole(doc), progress, Hooks { mp3: options, ..no_hooks() })
}

/// [`save_wav`] for any [`Container`]: the same atomic temporary-file-and-rename, the same streaming.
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

/// [`save`] with the AIFF kind chosen (ignored for WAV and FLAC).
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

/// How many bits of precision a sample type holds, for comparing depths.
fn depth_rank(ty: SampleType) -> u32 {
    match ty {
        SampleType::Int16 => 16,
        SampleType::Int24 => 24,
        SampleType::Int32 => 32,
        SampleType::Float32 | SampleType::Float64 => 64,
    }
}

/// The dither a save at `ty` uses (A4.4): the Save As `choice` when `ty` is lower than the file's
/// own depth, else the document's own, so a save at the file's depth stays bit-identical.
pub fn save_dither_for(doc: &DocState, ty: SampleType, choice: DitherSettings) -> DitherSettings {
    if depth_rank(ty) < depth_rank(SampleType::for_source(doc.source())) { choice } else { doc.source().dither }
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

/// Write a document part without changing the open document's save path.
pub fn write_file(doc: &DocState, target: &Path, kind: FileKind, part: &Part, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    match kind {
        FileKind::Wav(ty) => save_inner(doc, target, SaveFormat::Wav, ty, part, progress, Hooks { relocate: false, ..no_hooks() }),
    }
}

#[doc(hidden)]
pub fn write_failing_after(doc: &DocState, target: &Path, ty: SampleType, part: &Part, fail_after: u64) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Wav, ty, part, &mut |_| {}, Hooks { fail_after: Some(fail_after), relocate: false, ..no_hooks() })
}

/// [`save_wav`] that fails with an I/O error once `fail_after` frames are out (tests: a save
/// that dies halfway must leave the target whole).
#[doc(hidden)]
pub fn save_wav_failing_after(doc: &DocState, target: &Path, ty: SampleType, fail_after: u64) -> Result<(), SaveError> {
    save_failing_after(doc, target, SaveFormat::Wav, ty, fail_after)
}

/// [`save`] that fails with an I/O error once `fail_after` frames are out.
#[doc(hidden)]
pub fn save_failing_after(doc: &DocState, target: &Path, format: SaveFormat, ty: SampleType, fail_after: u64) -> Result<(), SaveError> {
    save_inner(doc, target, format, ty, &Part::whole(doc), &mut |_| {}, Hooks { fail_after: Some(fail_after), relocate: false, ..no_hooks() })
}

/// [`save_wav`] with the RIFF size above which the file is written as RF64 set to `threshold`
/// bytes instead of 4 GiB (tests: the RF64 writer without an 8 GB file).
#[doc(hidden)]
pub fn save_wav_rf64_over(doc: &DocState, target: &Path, ty: SampleType, threshold: u64) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), &mut |_| {}, Hooks { rf64_over: threshold, ..no_hooks() })
}
