//! Internal save execution hooks and hidden test entry points.

use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::dither::DitherSettings;
use crate::doc::DocState;
use crate::mp3_options::Mp3Options;

use super::super::formats::{AiffKind, Container, ExtraChunk, Part, SampleType, SaveError, SaveFormat, Transform, VORBIS_DEFAULT_QUALITY};
use super::super::writer::save_inner;

/// How one save runs. `fail_after` stops with an I/O error after some frames (tests: a save that
/// dies halfway must leave the target whole); `rf64_over` is the RIFF size above which a WAV
/// becomes RF64 (4 GiB; tests lower it); `aiff` is the AIFF kind; `relocate` records where the
/// source's chunks landed, which only a whole-document WAV save may do; `quality` is the Ogg
/// Vorbis VBR quality (-1 to 10).
#[derive(Clone, Copy)]
pub(in crate::save) struct Hooks<'a> {
    pub(in crate::save) fail_after: Option<u64>,
    pub(in crate::save) rf64_over: u64,
    pub(in crate::save) aiff: AiffKind,
    pub(in crate::save) relocate: bool,
    pub(in crate::save) quality: f32,
    /// The Wave64, CAF or AU layout to write instead of `format` (`None`: `format` as it is).
    pub(in crate::save) plain: Option<Container>,
    /// Whether the save writes the metadata (A262): off, the file holds only the format chunks and `data`,
    /// and no chunk of the source is copied.
    pub(in crate::save) metadata: bool,
    /// The chunks written after `data` when `metadata` is set.
    pub(in crate::save) extra: &'a [ExtraChunk],
    /// Whether a whole-document WAV save copies the source's chunks and the document's markers
    /// (`plan_chunks`). Off for a [`super::super::formats::Slice`]: its file holds only `data` and the slice's own chunks.
    pub(in crate::save) source_chunks: bool,
    /// Set from another thread to stop the save (A263).
    pub(in crate::save) cancel: Option<&'a AtomicBool>,
    /// Test only: wait this long after each 64 K-frame block.
    pub(in crate::save) block_delay: Duration,
    /// The batch runner's per-chunk change (`None` for every other save): the samples written are
    /// the transform's `channels`, not the document's.
    pub(in crate::save) transform: Option<&'a RefCell<Transform<'a>>>,
    /// MP3 only (A3.4): the bitrate and mono choices; the defaults for every other format.
    pub(in crate::save) mp3: Mp3Options,
    /// The Save As dither choice (A4.4), already resolved with [`super::save_dither_for`]; `None`: the document's own.
    pub(in crate::save) dither: Option<DitherSettings>,
}

/// Build the default [`Hooks`] configuration for a normal save.
pub(in crate::save) fn no_hooks<'a>() -> Hooks<'a> {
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

/// Write a document part as WAV, failing with an I/O error once `fail_after` frames are out.
#[doc(hidden)]
pub fn write_failing_after(doc: &DocState, target: &Path, ty: SampleType, part: &Part, fail_after: u64) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Wav, ty, part, &mut |_| {}, Hooks { fail_after: Some(fail_after), relocate: false, ..no_hooks() })
}

/// [`super::save_wav`] that fails with an I/O error once `fail_after` frames are out (tests: a save
/// that dies halfway must leave the target whole).
#[doc(hidden)]
pub fn save_wav_failing_after(doc: &DocState, target: &Path, ty: SampleType, fail_after: u64) -> Result<(), SaveError> {
    save_failing_after(doc, target, SaveFormat::Wav, ty, fail_after)
}

/// [`super::save`] that fails with an I/O error once `fail_after` frames are out.
#[doc(hidden)]
pub fn save_failing_after(doc: &DocState, target: &Path, format: SaveFormat, ty: SampleType, fail_after: u64) -> Result<(), SaveError> {
    save_inner(doc, target, format, ty, &Part::whole(doc), &mut |_| {}, Hooks { fail_after: Some(fail_after), relocate: false, ..no_hooks() })
}

/// [`super::save_wav`] with the RIFF size above which the file is written as RF64 set to `threshold`
/// bytes instead of 4 GiB (tests: the RF64 writer without an 8 GB file).
#[doc(hidden)]
pub fn save_wav_rf64_over(doc: &DocState, target: &Path, ty: SampleType, threshold: u64) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), &mut |_| {}, Hooks { rf64_over: threshold, ..no_hooks() })
}
