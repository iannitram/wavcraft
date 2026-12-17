//! Save (task 06): WAV, AIFF, FLAC, Ogg Vorbis (f93) and MP3 (A3.4, through [`save_mp3`]), and Sony Wave64, Apple CAF and Sun/NeXT AU (f91). The document is streamed out 64 K frames at a time with
//! [`DocState::read`], never flattened, so a three-hour file saves on an 8 GB machine. Integer
//! samples are `round(x · 2^(bits−1))`, clamped (dither and noise shaping, [`crate::dither`], only
//! when the document's `SourceFormat::dither` asks for them, A163): the exact inverse of how they
//! are read, so untouched audio saves bit for bit. Above 4 GiB a WAV is RF64; AIFF (32-bit sizes)
//! is refused there.
//!
//! **A save never damages the target:** it writes a temporary file in the same folder, syncs it,
//! and renames it over the target only when it is complete. Any failure removes that temporary
//! file and leaves the target as it was.
//!
//! **The temporary file is the save's own** (Codex review CX-W2/W6, 2026-10-19): a new name each
//! time, `.<name>.wavcraft-tmp-<16 random hex>`, made with exclusive create (never an existing
//! file, never through a link), locked and kept open while it is written, and removed only by
//! the save that made it. One left by a save that was killed (unlocked, untouched for a minute)
//! is removed by the next save of the same file; one whose save is still running stays.
//!
//! **WAV keeps the source's chunks** (Roadmap A272, A265, A256): only a whole-document WAV save
//! copies the source's chunks through and records where they landed. AIFF, FLAC and Ogg Vorbis are
//! written from the samples alone (Vorbis is lossy: the sample type is ignored there).

use std::cell::RefCell;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use craft_audio::flac::{Encoder as FlacEncoder, EncoderConfig as FlacEncoderConfig, STREAMINFO_OFFSET};
use craft_mp3::{Encoder as Mp3Encoder, EncoderConfig};
use soundcraft_audio_io::SampleFormat;

use crate::dither::{DitherSettings, Ditherer};
use crate::doc::edit::ChannelMask;
use crate::doc::{ChunkInfo, DocState, SourceFormat};
use crate::meta::Bext;
use crate::mp3_options::{Mp3Options, mp3_check, mp3_target_rate};
use crate::resample::{Quality as ResampleQuality, Resampler};
use crate::store::BLOCK_FRAMES;

/// How samples are stored in the saved file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleType {
    Int16,
    Int24,
    Int32,
    Float32,
    /// 64-bit float (raw, W64, CAF and AU; the samples are held as `f32`, so it is exact).
    Float64,
}

impl SampleType {
    fn bytes(self) -> usize {
        match self {
            SampleType::Int16 => 2,
            SampleType::Int24 => 3,
            SampleType::Int32 | SampleType::Float32 => 4,
            SampleType::Float64 => 8,
        }
    }

    fn is_float(self) -> bool {
        matches!(self, SampleType::Float32 | SampleType::Float64)
    }

    /// The short name used in presets and the control channel: `16`, `24`, `32`, `float`.
    pub fn key(self) -> &'static str {
        match self {
            SampleType::Int16 => "16",
            SampleType::Int24 => "24",
            SampleType::Int32 => "32",
            SampleType::Float32 => "float",
            SampleType::Float64 => "float64",
        }
    }

    /// The inverse of [`SampleType::key`] (`f32` and `32f` also mean float).
    pub fn parse(s: &str) -> Option<SampleType> {
        match s.trim().to_ascii_lowercase().as_str() {
            "16" => Some(SampleType::Int16),
            "24" => Some(SampleType::Int24),
            "32" => Some(SampleType::Int32),
            "float" | "f32" | "32f" => Some(SampleType::Float32),
            "float64" | "f64" | "64f" => Some(SampleType::Float64),
            _ => None,
        }
    }

    /// "16-bit", "32-bit float"…
    pub fn describe(self) -> &'static str {
        match self {
            SampleType::Int16 => "16-bit",
            SampleType::Int24 => "24-bit",
            SampleType::Int32 => "32-bit integer",
            SampleType::Float32 => "32-bit float",
            SampleType::Float64 => "64-bit float",
        }
    }

    /// The type a save keeps for a file opened from `src`. A 32-bit integer source saves as
    /// 32-bit float: samples are held as `f32`, which can't carry all 32 bits (task 06).
    pub fn for_source(src: &SourceFormat) -> SampleType {
        match src.sample_format {
            SampleFormat::Int8 | SampleFormat::Int16 => SampleType::Int16,
            SampleFormat::Int24 => SampleType::Int24,
            SampleFormat::Int32 | SampleFormat::Float32 | SampleFormat::Float64 | SampleFormat::Compressed => SampleType::Float32,
        }
    }
}

/// Why a save failed. The target is untouched in every case.
#[derive(Debug)]
pub enum SaveError {
    Io(io::Error),
    /// The document has no audio.
    Empty,
    /// The format cannot hold what was asked (FLAC and 32-bit samples).
    Unsupported(String),
    /// The save was cancelled: the temporary file is gone and the target is as it was (A263).
    Cancelled,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Io(e) => write!(f, "{e}"),
            SaveError::Empty => write!(f, "the file has no audio to save"),
            SaveError::Unsupported(why) => write!(f, "{why}"),
            SaveError::Cancelled => write!(f, "the save was cancelled"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<io::Error> for SaveError {
    fn from(e: io::Error) -> Self {
        SaveError::Io(e)
    }
}

/// The fixed temporary name saves used before the Codex review (`<name>.wavcraft-tmp`). Saves no
/// longer write or remove it: a file there may be another program's (CX-W2).
pub fn temp_path(target: &Path) -> PathBuf {
    let name = target.file_name().map_or_else(|| "untitled".into(), |n| n.to_string_lossy().into_owned());
    target.with_file_name(format!("{name}.wavcraft-tmp"))
}

/// The start of every temporary file name a save of `target` uses.
fn temp_prefix(target: &Path) -> String {
    let name = target.file_name().map_or_else(|| "untitled".into(), |n| n.to_string_lossy().into_owned());
    format!(".{name}.wavcraft-tmp-")
}

/// The temporary files of saves of `target` now beside it (running, or left by a kill).
pub fn temp_files(target: &Path) -> Vec<PathBuf> {
    let (dir, prefix) = (target.parent().unwrap_or(Path::new(".")), temp_prefix(target));
    let Ok(entries) = std::fs::read_dir(if dir.as_os_str().is_empty() { Path::new(".") } else { dir }) else { return Vec::new() };
    entries.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&prefix)).map(|e| e.path()).collect()
}

/// A leftover is removed only when nothing has written it for this long, as well as unlocked.
pub const LEFTOVER_AGE: Duration = Duration::from_secs(60);

/// A save's own temporary file: a fresh name, exclusive create, locked while it is written.
struct TempFile {
    path: PathBuf,
    file: File,
}

impl TempFile {
    fn create(target: &Path, owner_only: bool) -> io::Result<TempFile> {
        let prefix = temp_prefix(target);
        for _ in 0..16 {
            let path = target.with_file_name(format!("{prefix}{}", crate::random::hex(8)?));
            // create_new: O_CREAT|O_EXCL, which also refuses a link at that name.
            let mut opts = OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            if owner_only {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            #[cfg(not(unix))]
            let _ = owner_only; // Windows: the file inherits its folder's access list
            match opts.open(&path) {
                Ok(file) => {
                    file.try_lock().map_err(|e| io::Error::other(format!("could not lock the temporary file: {e}")))?;
                    return Ok(TempFile { path, file });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free name for the temporary file"))
    }
}

/// Remove the temporary files that saves of `target` left when they were killed: unlocked (the
/// system drops a dead program's locks) and untouched for [`LEFTOVER_AGE`]. Anything uncertain
/// (a link, locked, recent, unreadable) stays. Returns how many went.
pub fn remove_leftover_temps(target: &Path) -> usize {
    let mut removed = 0;
    for path in temp_files(target) {
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        let old = meta.modified().ok().and_then(|m| SystemTime::now().duration_since(m).ok()).is_some_and(|age| age >= LEFTOVER_AGE);
        if !meta.is_file() || !old {
            continue;
        }
        let Ok(file) = OpenOptions::new().read(true).write(true).open(&path) else { continue };
        if file.try_lock().is_err() {
            continue; // a save is still writing it
        }
        // Holding the lock, so no save can be using it; on Windows the handle must close first.
        drop(file);
        if std::fs::remove_file(&path).is_ok() {
            removed += 1;
            log::warn!(target: "wavcraft_core::save", "decision: removed a temporary file left by a save that was stopped: {}", path.display());
        }
    }
    removed
}

/// The file layouts a save can write besides the formats above (item f91): Sony Wave64, Apple
/// CAF (big-endian) and Sun/NeXT AU (big-endian), PCM and float only. `Wav` is the WAV writer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    Wav,
    W64,
    Caf,
    Au,
}

impl Container {
    /// The container for a file name's extension (`None` for one we do not write).
    pub fn from_path(path: &Path) -> Option<Container> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "wav" | "wave" | "bwf" => Some(Container::Wav),
            "w64" => Some(Container::W64),
            "caf" => Some(Container::Caf),
            "au" | "snd" => Some(Container::Au),
            _ => None,
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Container::Wav => "WAV",
            Container::W64 => "Wave64",
            Container::Caf => "CAF",
            Container::Au => "AU",
        }
    }

    fn big_endian(self) -> bool {
        matches!(self, Container::Caf | Container::Au)
    }
}

/// The file formats a save can write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFormat {
    Wav,
    /// Big-endian PCM; 32-bit float is AIFF-C `fl32`.
    Aiff,
    /// 16 or 24 bit only.
    Flac,
    /// Lossy, VBR by quality (-1 to 10); the sample type is ignored (f93).
    Vorbis,
    /// Lossy MP3 (A3.4, A3.13): written by the craft-mp3 encoder with the bitrate and mono choices
    /// of `save_mp3` (the defaults through `save`), streaming encoded frames directly to disk.
    /// Mono or stereo documents are supported; non-MP3 sample rates (such as 88.2 or 96 kHz) are
    /// resampled to a matching MPEG-1 rate (`32000`, `44100`, or `48000` Hz). More than two
    /// channels or an unsupported bitrate are refused with [`SaveError::Unsupported`]. The sample
    /// type is ignored, as for Vorbis.
    Mp3,
}

/// Lowest and highest Vorbis VBR quality (the libvorbis scale: -1 smallest, 10 best).
pub const VORBIS_QUALITY_RANGE: (f32, f32) = (-1.0, 10.0);
/// The quality a Vorbis save uses when none is given.
pub const VORBIS_DEFAULT_QUALITY: f32 = 5.0;

impl SaveFormat {
    /// The format a file name's extension asks for (`wav`, `aif`, `aiff`, `flac`; any case).
    pub fn from_path(path: &Path) -> Option<SaveFormat> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "wav" => Some(SaveFormat::Wav),
            "aif" | "aiff" => Some(SaveFormat::Aiff),
            "flac" => Some(SaveFormat::Flac),
            "ogg" | "oga" => Some(SaveFormat::Vorbis),
            "mp3" => Some(SaveFormat::Mp3),
            _ => None,
        }
    }

    /// The format of a source file, when a save can write it.
    pub fn from_file_format(f: soundcraft_audio_io::FileFormat) -> Option<SaveFormat> {
        match f {
            soundcraft_audio_io::FileFormat::Wav => Some(SaveFormat::Wav),
            soundcraft_audio_io::FileFormat::Aiff => Some(SaveFormat::Aiff),
            soundcraft_audio_io::FileFormat::Flac => Some(SaveFormat::Flac),
            _ => None,
        }
    }

    /// The short name used in presets and the control channel (`wav`, `aiff`, `flac`, `ogg`).
    pub fn key(self) -> &'static str {
        self.extension()
    }

    /// The inverse of [`SaveFormat::key`] (`aif` also means AIFF; `oga` also means Vorbis).
    pub fn parse(s: &str) -> Option<SaveFormat> {
        match s.trim().to_ascii_lowercase().as_str() {
            "wav" => Some(SaveFormat::Wav),
            "aiff" | "aif" => Some(SaveFormat::Aiff),
            "flac" => Some(SaveFormat::Flac),
            "ogg" | "oga" => Some(SaveFormat::Vorbis),
            "mp3" => Some(SaveFormat::Mp3),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SaveFormat::Wav => "WAV",
            SaveFormat::Aiff => "AIFF",
            SaveFormat::Flac => "FLAC",
            SaveFormat::Vorbis => "Ogg Vorbis",
            SaveFormat::Mp3 => "MP3",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            SaveFormat::Wav => "wav",
            SaveFormat::Aiff => "aiff",
            SaveFormat::Flac => "flac",
            SaveFormat::Vorbis => "ogg",
            SaveFormat::Mp3 => "mp3",
        }
    }

    /// Whether this format can hold `ty` samples.
    pub fn accepts(self, ty: SampleType) -> bool {
        match self {
            SaveFormat::Wav | SaveFormat::Vorbis | SaveFormat::Mp3 => true,
            SaveFormat::Aiff => ty != SampleType::Float64,
            SaveFormat::Flac => matches!(ty, SampleType::Int16 | SampleType::Int24),
        }
    }

    /// `ty` if this format holds it, else the nearest type it does (FLAC: 24-bit).
    pub fn fit(self, ty: SampleType) -> SampleType {
        if self.accepts(ty) { ty } else { SampleType::Int24 }
    }
}

/// How an AIFF file is written (f87). Only AIFF files use it. 32-bit float is always AIFF-C
/// `fl32` (big-endian) whatever the kind: `sowt` names little-endian *integer* samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiffKind {
    /// Classic AIFF: big-endian PCM, no compression field.
    #[default]
    Aiff,
    /// AIFF-C with `NONE` (uncompressed, big-endian).
    Aifc,
    /// AIFF-C with `sowt`: the same PCM, little-endian.
    AifcSowt,
}

impl AiffKind {
    pub const ALL: [AiffKind; 3] = [AiffKind::Aiff, AiffKind::Aifc, AiffKind::AifcSowt];

    /// `aiff`, `aifc`, `sowt`.
    pub fn key(self) -> &'static str {
        match self {
            AiffKind::Aiff => "aiff",
            AiffKind::Aifc => "aifc",
            AiffKind::AifcSowt => "sowt",
        }
    }

    pub fn parse(s: &str) -> Option<AiffKind> {
        match s.trim().to_ascii_lowercase().as_str() {
            "aiff" => Some(AiffKind::Aiff),
            "aifc" | "none" => Some(AiffKind::Aifc),
            "sowt" => Some(AiffKind::AifcSowt),
            _ => None,
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            AiffKind::Aiff => "AIFF, big-endian",
            AiffKind::Aifc => "AIFF-C, big-endian",
            AiffKind::AifcSowt => "AIFF-C, little-endian (sowt)",
        }
    }
}

/// A per-chunk change applied while a file is written (the batch runner's operations): the saved
/// file has `channels` channels, and `apply` fills `out` (that many buffers, each at least `n`
/// long) from the `n` frames of the document's channels in `input`. An error stops the save and
/// removes its temporary file (the batch runner's cancel).
pub type ApplyFn<'a> = &'a mut dyn FnMut(&[Vec<f32>], usize, &mut [Vec<f32>]) -> io::Result<()>;

/// The per-chunk change a [`save_wav_transformed`] applies.
pub struct Transform<'a> {
    pub channels: usize,
    pub apply: ApplyFn<'a>,
}

/// How one save runs. `fail_after` stops with an I/O error after some frames (tests: a save that
/// dies halfway must leave the target whole); `rf64_over` is the RIFF size above which a WAV
/// becomes RF64 (4 GiB; tests lower it); `aiff` is the AIFF kind; `relocate` records where the
/// source's chunks landed, which only a whole-document WAV save may do; `quality` is the Ogg
/// Vorbis VBR quality (-1 to 10).
#[derive(Clone, Copy)]
struct Hooks<'a> {
    fail_after: Option<u64>,
    rf64_over: u64,
    aiff: AiffKind,
    relocate: bool,
    quality: f32,
    /// The Wave64, CAF or AU layout to write instead of `format` (`None`: `format` as it is).
    plain: Option<Container>,
    /// Whether the save writes the metadata (A262): off, the file holds only the format chunks and `data`,
    /// and no chunk of the source is copied.
    metadata: bool,
    /// The chunks written after `data` when `metadata` is set.
    extra: &'a [ExtraChunk],
    /// Whether a whole-document WAV save copies the source's chunks and the document's markers
    /// (`plan_chunks`). Off for a [`Slice`]: its file holds only `data` and the slice's own chunks.
    source_chunks: bool,
    /// Set from another thread to stop the save (A263).
    cancel: Option<&'a AtomicBool>,
    /// Test only: wait this long after each 64 K-frame block.
    block_delay: Duration,
    /// The batch runner's per-chunk change (`None` for every other save): the samples written are
    /// the transform's `channels`, not the document's.
    transform: Option<&'a RefCell<Transform<'a>>>,
    /// MP3 only (A3.4): the bitrate and mono choices; the defaults for every other format.
    mp3: Mp3Options,
    /// The Save As dither choice (A4.4), already resolved with [`save_dither_for`]; `None`: the document's own.
    dither: Option<DitherSettings>,
}

fn no_hooks<'a>() -> Hooks<'a> {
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

/// A frame range and channel subset to write from a document.
#[derive(Debug, Clone)]
pub struct Part {
    pub frames: Range<u64>,
    pub channels: Vec<usize>,
}

impl Part {
    pub fn whole(doc: &DocState) -> Part {
        Part { frames: 0..doc.len_frames(), channels: (0..doc.channel_count()).collect() }
    }
    pub fn range(doc: &DocState, frames: Range<u64>, mask: ChannelMask) -> Part {
        let end = frames.end.min(doc.len_frames());
        Part { frames: frames.start.min(end)..end, channels: mask.active(doc.channel_count()) }
    }
}

/// An extra RIFF chunk written after the `data` chunk (markers, metadata). Other features
/// fill [`SaveOptions::extra_chunks`] with theirs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraChunk {
    pub id: [u8; 4],
    pub data: Vec<u8>,
}

/// What a WAV save writes besides the format and data chunks, and how it can be stopped (A262, A263).
#[derive(Debug)]
pub struct SaveOptions<'a> {
    /// "Include markers and other metadata" (A262): when false, the file holds only the format
    /// chunks (`fmt `, and `fact` where the sample type needs it) and `data`, and no chunk of
    /// the source file is copied.
    pub include_metadata: bool,
    /// The chunks that "metadata" means for this document, written after `data` only when
    /// `include_metadata` is set.
    pub extra_chunks: Vec<ExtraChunk>,
    /// Set from another thread to stop the save (A263): the temporary file is removed, the
    /// target untouched, and the save returns [`SaveError::Cancelled`].
    pub cancel: Option<&'a AtomicBool>,
    /// Test only: wait this long after each 64 K-frame block, so a cancel can be tested.
    pub block_delay: Duration,
    /// The Save As dither choice, resolved with [`save_dither_for`] (A4.4); `None`: the document's own.
    pub dither: Option<DitherSettings>,
}

impl Default for SaveOptions<'_> {
    /// Metadata on, no extra chunks, no cancel, no delay: the same file [`save_wav`] writes.
    fn default() -> Self {
        SaveOptions { include_metadata: true, extra_chunks: Vec::new(), cancel: None, block_delay: Duration::ZERO, dither: None }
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

/// A part of a document to write as a WAV file: some channels (in this order), a frame range,
/// and the bytes of the `cue `/`LIST` chunks to put after the audio (empty for none).
/// Used by Extract Channels and by exporting ranges (f79). A slice never copies the source's
/// chunks or the document's markers, even when it covers the whole document.
pub struct Slice {
    pub channels: Vec<usize>,
    pub range: Range<u64>,
    pub markers: Vec<u8>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Wav(SampleType),
}
impl FileKind {
    pub fn describe(self) -> String {
        match self {
            FileKind::Wav(ty) => format!("{} WAV", ty.describe()),
        }
    }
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

fn save_inner(
    doc: &DocState,
    target: &Path,
    format: SaveFormat,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> Result<(), SaveError> {
    if part.frames.start > part.frames.end || part.frames.end > doc.len_frames() || part.channels.iter().any(|&ch| ch >= doc.channel_count()) {
        return Err(SaveError::Io(io::Error::new(io::ErrorKind::InvalidInput, "invalid document part")));
    }
    let frames = part.frames.end.saturating_sub(part.frames.start);
    if frames == 0 || part.channels.is_empty() {
        return Err(SaveError::Empty);
    }
    if !format.accepts(ty) {
        return Err(SaveError::Unsupported(format!("{} cannot hold {} samples", format.name(), ty.describe())));
    }
    if format == SaveFormat::Mp3 {
        // Checked before the temporary file is made, so a refused save leaves no file behind.
        let channels = u16::try_from(part.channels.len()).unwrap_or(u16::MAX);
        mp3_check(doc.sample_rate(), channels, hooks.mp3).map_err(SaveError::Unsupported)?;
    }
    remove_leftover_temps(target);
    let tmp = TempFile::create(target, false).map_err(SaveError::Io)?;
    let TempFile { path: tmp, file } = tmp;
    // Written through the handle made by the exclusive create, never reopened by name.
    let (file, written) = match write_stream(doc, file, format, ty, part, progress, hooks) {
        Ok(done) => done,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            if e.kind() == io::ErrorKind::Interrupted && cancelled(hooks) {
                log::info!(target: "wavcraft_core::save", "save to {} cancelled, the file is unchanged", target.display());
                return Err(SaveError::Cancelled);
            }
            log::warn!(target: "wavcraft_core::save", "save to {} failed, the file is unchanged: {e}", target.display());
            return Err(SaveError::Io(e));
        }
    };
    if let Err(e) = std::fs::rename(&tmp, target) {
        drop(file);
        // The Windows dev machine's review (2026-10-19): a failed save leaves nothing behind. The target is
        // untouched (the rename did not happen) and this save's temporary file goes too.
        let _ = std::fs::remove_file(&tmp);
        log::warn!(target: "wavcraft_core::save", "could not replace {}, the file is unchanged: {e}", target.display());
        return Err(SaveError::Io(io::Error::new(e.kind(), format!("could not replace the file ({e}); it is unchanged"))));
    }
    drop(file);
    // The file on disk now holds the chunks at new places: later saves copy from there. Only a
    // WAV has a RIFF chunk table to copy from; an AIFF or FLAC file must not be recorded.
    // A save without metadata holds none of the source's chunks, so it must not be recorded either.
    if hooks.relocate && hooks.metadata && format == SaveFormat::Wav {
        doc.source().relocated.set(target.to_path_buf(), written);
    }
    log::info!(target: "wavcraft_core::save", "saved {} frames as {} {} to {}", frames, ty.describe(), hooks.plain.map_or(format.name(), Container::describe), target.display());
    Ok(())
}

/// One chunk of the saved file after `fmt `/`fact`, in the order it is written.
enum Item {
    /// The samples (written fresh from the document).
    Data,
    /// A chunk the app owns and writes fresh: `bext`, `LIST`/`INFO`.
    Fresh { id: [u8; 4], body: Vec<u8> },
    /// A chunk of the source file, streamed through unchanged.
    Copy(ChunkInfo),
}

/// Chunks the app writes itself or that a save makes stale, so never copied from the source:
/// the format and size chunks, padding, the peak envelope (the audio changed), and the cue list
/// and `adtl` labels (the marker code owns them).
const NOT_COPIED: [&[u8; 4]; 7] = [b"fmt ", b"fact", b"ds64", b"JUNK", b"PEAK", b"cue ", b"data"];

/// The EBU R98 coding-history line for a save.
fn coding_line(ty: SampleType, rate: u32, channels: usize) -> String {
    let mode = match channels {
        1 => "mono",
        2 => "stereo",
        _ => "multi",
    };
    format!("A=PCM,F={rate},W={},M={mode},T=WavCraft", ty.bytes() * 8)
}

/// A chunk of the source is copied only if the file still has it where the table says.
fn source_chunk_is_intact(f: &mut File, len: u64, c: &ChunkInfo) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let mut head = [0u8; 8];
    c.offset.checked_add(8).and_then(|b| b.checked_add(c.size)).is_some_and(|end| end <= len)
        && f.seek(SeekFrom::Start(c.offset)).is_ok()
        && f.read_exact(&mut head).is_ok()
        && head[..4] == c.id
        && u64::from(u32::from_le_bytes([head[4], head[5], head[6], head[7]])) == c.size
}

/// The chunks after `fmt `/`fact` (Roadmap A272, A265, A256): the source's chunks in their
/// original order, the app's own (`data`, `bext`, an edited `LIST`/`INFO`) written fresh in
/// their place, and the source file itself kept open to stream the rest from.
fn plan_chunks(doc: &DocState, ty: SampleType, metadata: bool) -> (Vec<Item>, Option<File>) {
    if !metadata {
        return (vec![Item::Data], None);
    }
    let src = doc.source();
    let meta = &src.meta;
    let (path, chunks) = src.relocated.get().unwrap_or_else(|| (src.path.clone(), src.chunks.clone()));
    let usable = src.format == soundcraft_audio_io::FileFormat::Wav && !path.as_os_str().is_empty();
    let mut file = if usable { File::open(&path).ok() } else { None };
    let len = file.as_ref().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len());
    let bext = meta.bext.as_ref().map(|b| {
        let history = Bext::with_history_line(&b.coding_history, &coding_line(ty, doc.sample_rate(), doc.channel_count()));
        Item::Fresh { id: *b"bext", body: b.to_bytes(b.time_reference.saturating_add(doc.start_shift()), &history) }
    });
    let info = (!meta.info.0.is_empty()).then(|| Item::Fresh { id: *b"LIST", body: meta.info.to_bytes() });
    let has_ixml_chunk = chunks.iter().any(|c| c.id == *b"iXML");
    let mut ixml = (meta.chnames_edited && (meta.ixml.is_some() || !has_ixml_chunk))
        .then(|| Item::Fresh { id: *b"iXML", body: crate::meta::ixml_with_names(meta.ixml.as_deref(), &meta.chnames) });
    // f62: the XMP packet is always written from the model (it keeps the text it read, so an
    // unedited one comes back byte for byte): the saved file may hold an edit an undone step does not.
    let mut xmp = if meta.xmp_problem.is_none() { meta.xmp.as_ref().map(|x| Item::Fresh { id: *b"_PMX", body: x.to_bytes() }) } else { None };
    let (mut have_xmp, drop_xmp) = (false, meta.xmp.is_none() && meta.xmp_problem.is_none());
    let (mut bext, mut info) = (bext, info);
    let mut plan = Vec::new();
    let (mut have_data, mut have_info) = (false, false);
    for c in &chunks {
        let Some(f) = file.as_mut() else { break };
        if c.id == *b"data" {
            if !have_data {
                plan.push(Item::Data);
                have_data = true;
            }
            continue;
        }
        if NOT_COPIED.contains(&&c.id) {
            continue;
        }
        if !source_chunk_is_intact(f, len, c) {
            log::warn!(target: "wavcraft_core::save", "the {} chunk is no longer in the source file where it was; it is not kept", c.id_str());
            continue;
        }
        if c.id == *b"bext" && meta.bext.is_some() {
            plan.extend(bext.take());
        } else if c.id == *b"iXML" && meta.ixml.is_some() {
            if meta.chnames_edited {
                plan.extend(ixml.take());
            } else {
                plan.push(Item::Copy(c.clone()));
            }
        } else if c.id == *b"LIST" && is_list(f, c, b"INFO") {
            if meta.info_edited {
                if !have_info {
                    plan.extend(info.take());
                }
            } else {
                plan.push(Item::Copy(c.clone()));
            }
            have_info = true;
        } else if c.id == *b"_PMX" && drop_xmp {
            // The step has no packet (an earlier save added one): none is kept.
        } else if c.id == *b"_PMX" && !have_xmp && xmp.is_some() {
            // The packet takes the place of the first `_PMX`; a later one is copied through.
            plan.extend(xmp.take());
            have_xmp = true;
        } else if c.id == *b"LIST" && is_list(f, c, b"adtl") {
            // The marker code owns the labels with the cue list.
        } else {
            plan.push(Item::Copy(c.clone()));
        }
    }
    if let Some(b) = bext.take() {
        plan.insert(0, b);
    }
    if !have_data {
        plan.push(Item::Data);
    }
    if !have_info {
        plan.extend(info.take());
    }
    plan.extend(ixml.take());
    plan.extend(xmp.take());
    // Markers (A183): the cue list and its `adtl` labels, written fresh after everything else.
    if let Some((cue, adtl)) = doc.markers().to_wav_bodies() {
        plan.push(Item::Fresh { id: *b"cue ", body: cue });
        plan.push(Item::Fresh { id: *b"LIST", body: adtl });
    }
    (plan, file)
}

/// The bytes of every chunk after the `data` chunk's header, pads included: the part of the
/// RIFF size the header writer cannot know by itself.
fn plan_extra(plan: &[Item]) -> u64 {
    plan.iter()
        .map(|i| match i {
            Item::Data => 0,
            Item::Fresh { body, .. } => 8 + body.len() as u64 + (body.len() as u64 & 1),
            Item::Copy(c) => 8 + c.size + (c.size & 1),
        })
        .sum()
}

/// Whether the `LIST` chunk `c` has the form type `form`.
fn is_list(f: &mut File, c: &ChunkInfo, form: &[u8; 4]) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let mut t = [0u8; 4];
    c.size >= 4 && f.seek(SeekFrom::Start(c.offset + 8)).is_ok() && f.read_exact(&mut t).is_ok() && &t == form
}

/// Stream the document into `file` in `format`; durable (synced) before it returns. Returns the
/// file and, for a WAV, the chunk table it now holds (empty for AIFF, FLAC and Vorbis).
fn write_stream(
    doc: &DocState,
    file: File,
    format: SaveFormat,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> io::Result<(File, Vec<ChunkInfo>)> {
    if format == SaveFormat::Vorbis {
        return write_vorbis_stream(doc, file, part, progress, hooks).map(|file| (file, Vec::new()));
    }
    if format == SaveFormat::Mp3 {
        return write_mp3_stream(doc, file, part, progress, hooks).map(|file| (file, Vec::new()));
    }
    if let Some(container) = hooks.plain {
        // Wave64, CAF and AU have no RIFF chunk table: nothing is recorded for a later copy.
        return write_plain(doc, file, container, ty, part, progress, hooks).map(|file| (file, Vec::new()));
    }
    let frames = part.frames.end - part.frames.start;
    let channels = part.channels.len();
    let mut out = BufWriter::with_capacity(1 << 20, file);
    let mut table = Vec::new();
    match format {
        SaveFormat::Wav => {
            let out_channels = hooks.transform.map_or(channels, |c| c.borrow().channels);
            let ch16 = u16::try_from(out_channels).map_err(|_| invalid("too many channels for WAV"))?;
            let whole = part.frames.start == 0 && part.frames.end == doc.len_frames() && part.channels.iter().copied().eq(0..doc.channel_count());
            let (mut plan, mut source) = if whole && hooks.source_chunks { plan_chunks(doc, ty, hooks.metadata) } else { (vec![Item::Data], None) };
            if hooks.metadata {
                // A262: the caller's chunks go last, so the RIFF size and the relocation table cover them.
                plan.extend(hooks.extra.iter().map(|c| Item::Fresh { id: c.id, body: c.data.clone() }));
            }
            // More than two channels, or a speaker mask the file came with, is written as
            // WAVE_FORMAT_EXTENSIBLE with that mask (0 for an unlabelled file), so the count and
            // the labels survive a save (A134). The mask only applies when its speakers are these channels.
            let mask = crate::channels::usable_mask(doc.source().channel_mask, out_channels);
            let extensible = (out_channels > 2 || mask.is_some()).then(|| mask.unwrap_or(0));
            let (data_len, mut pos) = write_header(&mut out, ch16, doc.sample_rate(), ty, frames, plan_extra(&plan), extensible, hooks.rf64_over)?;
            for item in &plan {
                match item {
                    Item::Data => {
                        table.push(ChunkInfo { id: *b"data", offset: pos, size: data_len });
                        out.write_all(b"data")?;
                        out.write_all(&u32::try_from(data_len).unwrap_or(u32::MAX).to_le_bytes())?;
                        write_pcm(&mut out, doc, ty, part, progress, hooks, false)?;
                        if data_len & 1 == 1 {
                            out.write_all(&[0])?;
                        }
                        pos += 8 + data_len + (data_len & 1);
                    }
                    Item::Fresh { id, body } => {
                        table.push(ChunkInfo { id: *id, offset: pos, size: body.len() as u64 });
                        out.write_all(id)?;
                        out.write_all(&(body.len() as u32).to_le_bytes())?;
                        out.write_all(body)?;
                        if body.len() & 1 == 1 {
                            out.write_all(&[0])?;
                        }
                        pos += 8 + body.len() as u64 + (body.len() as u64 & 1);
                    }
                    Item::Copy(c) => {
                        use std::io::{Read, Seek, SeekFrom};
                        let f = source.as_mut().ok_or_else(|| io::Error::other("the source file went away"))?;
                        f.seek(SeekFrom::Start(c.offset + 8))?;
                        table.push(ChunkInfo { id: c.id, offset: pos, size: c.size });
                        out.write_all(&c.id)?;
                        out.write_all(&(c.size as u32).to_le_bytes())?;
                        let copied = io::copy(&mut f.take(c.size), &mut out)?;
                        if copied != c.size {
                            return Err(io::Error::new(
                                io::ErrorKind::UnexpectedEof,
                                format!("the {} chunk of the source file changed while saving", c.id_str()),
                            ));
                        }
                        if c.size & 1 == 1 {
                            out.write_all(&[0])?;
                        }
                        pos += 8 + c.size + (c.size & 1);
                    }
                }
            }
        }
        SaveFormat::Aiff => {
            let ch16 = i16::try_from(channels).map_err(|_| invalid("too many channels for AIFF"))?;
            // f100 (A184): the markers go after the audio as one `MARK` chunk, for a whole-document
            // save with metadata on (A262 off drops markers with the rest).
            let whole = part.frames.start == 0 && part.frames.end == doc.len_frames() && part.channels.iter().copied().eq(0..doc.channel_count());
            let marks = if whole && hooks.metadata { doc.markers().to_aiff_mark() } else { Vec::new() };
            let data_len = write_aiff_header(&mut out, ch16, doc.sample_rate(), ty, frames, hooks.aiff, marks.len() as u64)?;
            // Big-endian, except little-endian integers (`sowt`); float is always `fl32`.
            let big = !(hooks.aiff == AiffKind::AifcSowt && ty != SampleType::Float32);
            write_pcm(&mut out, doc, ty, part, progress, hooks, big)?;
            if data_len & 1 == 1 {
                out.write_all(&[0])?;
            }
            out.write_all(&marks)?;
        }
        SaveFormat::Flac => {
            let bits = if ty == SampleType::Int16 { 16 } else { 24 };
            let ch8 = check_flac_params(channels, doc.sample_rate(), bits, frames)?;
            let cfg = flac_config(doc.sample_rate(), ch8, bits as u8);
            let block_size = usize::from(cfg.block_size);
            let mut enc = FlacEncoder::new(cfg).map_err(|e| invalid(&e.to_string()))?;
            out.write_all(&enc.header(&[]))?;
            let mut dithers: Vec<Ditherer> = (0..channels).map(|ch| Ditherer::new(&hooks.dither.unwrap_or(doc.source().dither), ch)).collect();
            let mut planar = vec![Vec::with_capacity(block_size); channels];
            stream_samples(doc, part, progress, hooks, |bufs, n| {
                for start in (0..n).step_by(block_size) {
                    let end = (start + block_size).min(n);
                    for ((b, d), p) in bufs.iter().zip(dithers.iter_mut()).zip(planar.iter_mut()) {
                        p.clear();
                        p.extend(b[start..end].iter().map(|&x| d.quantize(x, bits)));
                    }
                    let refs: Vec<&[i32]> = planar.iter().map(Vec::as_slice).collect();
                    let bytes = enc.encode(&refs).map_err(|e| invalid(&e.to_string()))?;
                    out.write_all(&bytes)?;
                }
                Ok(())
            })?;
            out.write_all(&enc.finish())?;
            out.flush()?;
            out.seek(SeekFrom::Start(STREAMINFO_OFFSET))?;
            out.write_all(&enc.streaminfo())?;
        }
        SaveFormat::Vorbis => return Err(invalid("Vorbis has its own writer")),
        SaveFormat::Mp3 => return Err(invalid("MP3 has its own writer")),
    }
    let file = out.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok((file, table))
}

/// Wave64, CAF or AU: the header, then the samples of `part` (big-endian for CAF and AU), padded
/// as the container asks, durable before it returns.
fn write_plain(
    doc: &DocState,
    file: File,
    container: Container,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> io::Result<File> {
    let frames = part.frames.end - part.frames.start;
    let channels = u16::try_from(part.channels.len()).map_err(|_| invalid("too many channels"))?;
    let rate = doc.sample_rate();
    let mut out = BufWriter::with_capacity(1 << 20, file);
    let data_len = match container {
        Container::W64 => write_w64_header(&mut out, channels, rate, ty, frames)?,
        Container::Caf => write_caf_header(&mut out, channels, rate, ty, frames)?,
        Container::Au => write_au_header(&mut out, channels, rate, ty, frames)?,
        Container::Wav => return Err(invalid("WAV has its own writer")),
    };
    write_pcm(&mut out, doc, ty, part, progress, hooks, container.big_endian())?;
    // Wave64 pads its data to a multiple of 8 bytes; CAF and AU do not pad.
    let pad = match container {
        Container::W64 => (8 - data_len % 8) % 8,
        _ => 0,
    };
    out.write_all(&[0u8; 8][..pad as usize])?;
    let file = out.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(file)
}

/// The Ogg Vorbis writer: the encoder owns the buffered file while it runs and hands it back at
/// the end; blocks of 64 K frames go in as they are read from the document.
fn write_vorbis_stream(doc: &DocState, file: File, part: &Part, progress: &mut dyn FnMut(f64), hooks: Hooks) -> io::Result<File> {
    let channels = part.channels.len();
    let rate = std::num::NonZeroU32::new(doc.sample_rate()).ok_or_else(|| invalid("sample rate 0"))?;
    let ch8 = u8::try_from(channels).ok().and_then(std::num::NonZeroU8::new).ok_or_else(|| invalid("too many channels for Vorbis (255 at most)"))?;
    let out = BufWriter::with_capacity(1 << 20, file);
    let mut builder = vorbis_rs::VorbisEncoderBuilder::new(rate, ch8, out).map_err(invalid_err)?;
    builder.bitrate_management_strategy(vorbis_rs::VorbisBitrateManagementStrategy::QualityVbr { target_quality: hooks.quality / 10.0 });
    let mut enc = builder.build().map_err(invalid_err)?;
    stream_samples(doc, part, progress, hooks, |bufs, n| {
        let block: Vec<&[f32]> = bufs.iter().map(|b| &b[..n]).collect();
        enc.encode_audio_block(&block).map_err(invalid_err)
    })?;
    let out = enc.finish().map_err(invalid_err)?;
    let file = out.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(file)
}

/// Mix stereo `bufs` (`n` frames) into `mixed[..n]` as `(L + R) * 0.5`.
fn mix_stereo_to_mono<'a>(bufs: &[Vec<f32>], n: usize, mixed: &'a mut [f32]) -> io::Result<&'a [f32]> {
    let (Some(left), Some(right)) = (bufs.first(), bufs.get(1)) else {
        return Err(invalid("MP3 mixdown needs two channels"));
    };
    let out = mixed.get_mut(..n).ok_or_else(|| invalid("MP3 mixdown block is too long"))?;
    for ((m, l), r) in out.iter_mut().zip(left.iter()).zip(right.iter()) {
        *m = (l + r) * 0.5;
    }
    Ok(&mixed[..n])
}

/// Flush any encoded bytes in `mp3_buf` directly to `out`, keeping `mp3_buf` capacity O(1).
fn flush_mp3_buf(mp3_buf: &mut Vec<u8>, out: &mut File, total_written: &mut u64) -> io::Result<()> {
    if !mp3_buf.is_empty() {
        out.write_all(mp3_buf)?;
        *total_written += mp3_buf.len() as u64;
        mp3_buf.clear();
    }
    Ok(())
}

/// Encode `bufs` (`n` frames, optionally mixed to mono) into `mp3_buf` and flush it directly to
/// `out`, keeping `mp3_buf` capacity O(1) across blocks.
#[allow(clippy::too_many_arguments)]
fn encode_and_flush_mp3(
    enc: &mut Mp3Encoder,
    bufs: &[Vec<f32>],
    n: usize,
    mix_down: bool,
    mixed: &mut [f32],
    mp3_buf: &mut Vec<u8>,
    out: &mut File,
    total_written: &mut u64,
) -> io::Result<()> {
    if mix_down {
        let mono = mix_stereo_to_mono(bufs, n, mixed)?;
        let block: [&[f32]; 1] = [mono];
        enc.encode_planar(&block, mp3_buf);
    } else {
        let block: Vec<&[f32]> = bufs.iter().map(|b| &b[..n]).collect();
        enc.encode_planar(&block, mp3_buf);
    }
    flush_mp3_buf(mp3_buf, out, total_written)
}

/// Resample `src[..win_len]` into `dst[..n_out]` for output frames starting at `out_at`.
fn resample_block(resampler: &Resampler, src: &[f32], win_lo: u64, out_at: u64, dst: &mut [f32]) {
    for (i, sample) in dst.iter_mut().enumerate() {
        let x = resampler.doc_position(0.0, out_at + i as u64) - win_lo as f64;
        *sample = resampler.sample_at(src, x);
    }
}

/// Stream `part` through [`Resampler`] (`Quality::High`) in bounded blocks and feed `enc`.
#[allow(clippy::too_many_arguments)]
fn stream_resampled_mp3(
    doc: &DocState,
    part: &Part,
    in_rate: u32,
    out_rate: u32,
    mix_down: bool,
    enc: &mut Mp3Encoder,
    mp3_buf: &mut Vec<u8>,
    out: &mut File,
    total_written: &mut u64,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> io::Result<()> {
    let resampler = Resampler::new(in_rate, out_rate, ResampleQuality::High);
    let in_frames = part.frames.end.saturating_sub(part.frames.start);
    let total_out = resampler.out_frames(0.0, in_frames as f64);
    if total_out == 0 {
        return Ok(());
    }
    let out_chunk = ((BLOCK_FRAMES as f64 / resampler.ratio().max(1.0)).floor() as usize).clamp(1024, BLOCK_FRAMES);
    let hw = resampler.half_width().ceil() as i64 + 1;
    let out_channels = if mix_down { 1 } else { part.channels.len() };
    let mut in_bufs: Vec<Vec<f32>> = vec![Vec::new(); part.channels.len()];
    let mut mixed_in: Vec<f32> = Vec::new();
    let mut out_bufs: Vec<Vec<f32>> = vec![vec![0.0; out_chunk]; out_channels];
    let mut out_at = 0u64;
    while out_at < total_out {
        if cancelled(hooks) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let n_out = (total_out - out_at).min(out_chunk as u64) as usize;
        let first_src = resampler.doc_position(0.0, out_at);
        let last_src = resampler.doc_position(0.0, out_at + n_out as u64 - 1);
        let win_lo = (first_src.floor() as i64 - hw).max(0) as u64;
        let win_hi = ((last_src.ceil() as i64 + hw + 1).max(0) as u64).min(in_frames).max(win_lo);
        let win_len = (win_hi - win_lo) as usize;
        for (&ch, buf) in part.channels.iter().zip(in_bufs.iter_mut()) {
            if buf.len() < win_len {
                buf.resize(win_len, 0.0);
            }
            let got = doc.read(ch, part.frames.start + win_lo, &mut buf[..win_len])?;
            if got != win_len {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("channel {ch} gave {got} of {win_len} frames at {win_lo}")));
            }
        }
        if mix_down {
            if mixed_in.len() < win_len {
                mixed_in.resize(win_len, 0.0);
            }
            let mono = mix_stereo_to_mono(&in_bufs, win_len, &mut mixed_in)?;
            let out_ch = out_bufs.first_mut().ok_or_else(|| invalid("MP3 output buffer missing"))?;
            resample_block(&resampler, mono, win_lo, out_at, &mut out_ch[..n_out]);
        } else {
            for (src_buf, out_ch) in in_bufs.iter().zip(out_bufs.iter_mut()) {
                resample_block(&resampler, &src_buf[..win_len], win_lo, out_at, &mut out_ch[..n_out]);
            }
        }
        let block: Vec<&[f32]> = out_bufs.iter().map(|b| &b[..n_out]).collect();
        enc.encode_planar(&block, mp3_buf);
        flush_mp3_buf(mp3_buf, out, total_written)?;
        out_at += n_out as u64;
        if hooks.fail_after.is_some_and(|f| win_hi >= f && out_at < total_out) {
            return Err(io::Error::other("test: the disk went away"));
        }
        progress(out_at as f64 / total_out as f64);
        if !hooks.block_delay.is_zero() {
            std::thread::sleep(hooks.block_delay);
        }
    }
    if cancelled(hooks) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
    }
    Ok(())
}

/// The MP3 writer (A3.4, A3.13): encodes 64 K-frame blocks (resampling non-MP3 document rates via
/// [`Resampler`] at [`ResampleQuality::High`]), writes completed frames directly into `file`
/// through a reusable O(1) buffer, and seeks back to offset 0 to patch the finished Info/Xing
/// frame on completion.
fn write_mp3_stream(doc: &DocState, mut file: File, part: &Part, progress: &mut dyn FnMut(f64), hooks: Hooks) -> io::Result<File> {
    let channels = u16::try_from(part.channels.len()).map_err(|_| invalid("too many channels for MP3"))?;
    let in_rate = doc.sample_rate();
    let out_rate = mp3_target_rate(in_rate).ok_or_else(|| invalid("MP3 cannot export a 0 Hz document"))?;
    // With mono set, a stereo document is mixed down to one channel (A3.5); a mono document is
    // encoded as it is.
    let mix_down = hooks.mp3.mono && channels == 2;
    let out_channels: u16 = if hooks.mp3.mono { 1 } else { channels };
    let config = EncoderConfig::new(out_rate, out_channels, hooks.mp3.bitrate_kbps);
    let mut enc = Mp3Encoder::new(config).map_err(|e| invalid(&format!("MP3 encoder: {e}")))?;
    let mut mp3_buf: Vec<u8> = Vec::with_capacity(64 * 1024);
    let mut total_written = 0u64;

    if in_rate == out_rate {
        let mut mixed: Vec<f32> = if mix_down { vec![0.0; BLOCK_FRAMES] } else { Vec::new() };
        stream_samples(doc, part, progress, hooks, |bufs, n| {
            encode_and_flush_mp3(&mut enc, bufs, n, mix_down, &mut mixed, &mut mp3_buf, &mut file, &mut total_written)
        })?;
    } else {
        stream_resampled_mp3(doc, part, in_rate, out_rate, mix_down, &mut enc, &mut mp3_buf, &mut file, &mut total_written, progress, hooks)?;
    }

    let tag = enc.finish(&mut mp3_buf);
    flush_mp3_buf(&mut mp3_buf, &mut file, &mut total_written)?;
    if let Some(tag) = tag {
        let head = tag.as_bytes();
        if total_written < head.len() as u64 {
            return Err(invalid("MP3 encoder gave a short stream"));
        }
        // Overwrite the placeholder Info frame at offset 0. `InfoTag::write_to` is not used
        // because it indexes a whole-stream slice; seeking in the atomic temp file keeps RAM O(1).
        file.seek(SeekFrom::Start(0))?;
        file.write_all(head)?;
    }
    file.sync_all()?;
    Ok(file)
}

/// The PCM samples of `part` in `ty`, written to `out` (`big`: big-endian).
fn write_pcm(
    out: &mut impl Write,
    doc: &DocState,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
    big: bool,
) -> io::Result<()> {
    let mut xf = hooks.transform.map(|c| c.borrow_mut());
    let out_channels = xf.as_ref().map_or(part.channels.len(), |t| t.channels);
    let mut tbufs = vec![vec![0f32; BLOCK_FRAMES]; if xf.is_some() { out_channels } else { 0 }];
    let mut bytes = Vec::with_capacity(BLOCK_FRAMES * out_channels * ty.bytes());
    // A163: one quantiser per written channel for the whole file, so its noise and filter state
    // carry across blocks. With the document's dither off it is plain [`quantize`].
    let mut dithers: Vec<Ditherer> = (0..out_channels).map(|ch| Ditherer::new(&hooks.dither.unwrap_or(doc.source().dither), ch)).collect();
    stream_samples(doc, part, progress, hooks, |bufs, n| {
        let bufs: &[Vec<f32>] = match xf.as_mut() {
            Some(t) => {
                (t.apply)(bufs, n, &mut tbufs)?;
                &tbufs
            }
            None => bufs,
        };
        bytes.clear();
        for i in 0..n {
            for (buf, dither) in bufs.iter().zip(dithers.iter_mut()) {
                push_sample(&mut bytes, buf[i], ty, big, dither);
            }
        }
        out.write_all(&bytes)
    })
}

/// Read `part` 64 K frames at a time and hand each block to `emit` with the number of frames
/// filled. The one sample loop: progress and the test failure point live here, for every format.
fn stream_samples(
    doc: &DocState,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
    mut emit: impl FnMut(&[Vec<f32>], usize) -> io::Result<()>,
) -> io::Result<()> {
    let frames = part.frames.end - part.frames.start;
    let mut bufs = vec![vec![0f32; BLOCK_FRAMES]; part.channels.len()];
    let mut at = 0u64;
    while at < frames {
        if cancelled(hooks) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let n = (frames - at).min(BLOCK_FRAMES as u64) as usize;
        for (&ch, buf) in part.channels.iter().zip(bufs.iter_mut()) {
            let got = doc.read(ch, part.frames.start + at, &mut buf[..n])?;
            if got != n {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("channel {ch} gave {got} of {n} frames at {at}")));
            }
        }
        emit(&bufs, n)?;
        at += n as u64;
        if hooks.fail_after.is_some_and(|f| at >= f && at < frames) {
            return Err(io::Error::other("test: the disk went away"));
        }
        progress(at as f64 / frames as f64);
        if !hooks.block_delay.is_zero() {
            std::thread::sleep(hooks.block_delay);
        }
    }
    if cancelled(hooks) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
    }
    Ok(())
}

/// Whether the save has been asked to stop (A263).
fn cancelled(hooks: Hooks) -> bool {
    hooks.cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

/// One sample as bytes: little-endian unless `big`.
fn push_sample(bytes: &mut Vec<u8>, x: f32, ty: SampleType, big: bool, dither: &mut Ditherer) {
    let mut quantize = |x: f32, bits: u32| dither.quantize(x, bits);
    match (ty, big) {
        (SampleType::Int16, false) => bytes.extend_from_slice(&(quantize(x, 16) as i16).to_le_bytes()),
        (SampleType::Int16, true) => bytes.extend_from_slice(&(quantize(x, 16) as i16).to_be_bytes()),
        (SampleType::Int24, false) => bytes.extend_from_slice(&quantize(x, 24).to_le_bytes()[..3]),
        (SampleType::Int24, true) => bytes.extend_from_slice(&quantize(x, 24).to_be_bytes()[1..]),
        (SampleType::Int32, false) => bytes.extend_from_slice(&quantize(x, 32).to_le_bytes()),
        (SampleType::Int32, true) => bytes.extend_from_slice(&quantize(x, 32).to_be_bytes()),
        (SampleType::Float32, false) => bytes.extend_from_slice(&x.to_le_bytes()),
        (SampleType::Float32, true) => bytes.extend_from_slice(&x.to_be_bytes()),
        (SampleType::Float64, false) => bytes.extend_from_slice(&f64::from(x).to_le_bytes()),
        (SampleType::Float64, true) => bytes.extend_from_slice(&f64::from(x).to_be_bytes()),
    }
}

/// The AIFF header up to the first sample; returns the data size. AIFF-C (a `FVER` chunk and a
/// compression type in `COMM`) is written for 32-bit float (`fl32`) and when `kind` asks for it
/// (`NONE`, or `sowt` for little-endian integers). Sizes are 32 bits: a longer file is refused
/// (use WAV, which goes to RF64). `extra` is the bytes of the chunks written after the samples
/// (the `MARK` chunk), counted in the `FORM` size.
fn write_aiff_header(
    out: &mut impl Write,
    channels: i16,
    sample_rate: u32,
    ty: SampleType,
    frames: u64,
    kind: AiffKind,
    extra: u64,
) -> io::Result<u64> {
    let bytes = ty.bytes() as u64;
    let data_len = frames.checked_mul(channels as u64).and_then(|s| s.checked_mul(bytes)).ok_or_else(|| invalid("AIFF too long"))?;
    let (comp, name): (Option<&[u8; 4]>, &[u8]) = match (ty, kind) {
        (SampleType::Float32, _) => (Some(b"fl32"), b"32-bit floating point"),
        (_, AiffKind::Aiff) => (None, b""),
        (_, AiffKind::Aifc) => (Some(b"NONE"), b"not compressed"),
        (_, AiffKind::AifcSowt) => (Some(b"sowt"), b""),
    };
    let aifc = comp.is_some();
    let written = 1 + name.len() as u32; // count byte + text, padded to an even length
    let pstring = written + (written & 1);
    let comm_len: u32 = if aifc { 18 + 4 + pstring } else { 18 };
    let ssnd_len = 8 + data_len;
    let form_len = 4 + if aifc { 12 } else { 0 } + (8 + u64::from(comm_len)) + 8 + ssnd_len + (data_len & 1) + extra;
    let form_len = u32::try_from(form_len).map_err(|_| invalid("too long for AIFF (4 GiB limit): save as WAV or FLAC"))?;
    let frames32 = u32::try_from(frames).map_err(|_| invalid("too long for AIFF"))?;
    out.write_all(b"FORM")?;
    out.write_all(&form_len.to_be_bytes())?;
    out.write_all(if aifc { b"AIFC" } else { b"AIFF" })?;
    if aifc {
        out.write_all(b"FVER")?;
        out.write_all(&4u32.to_be_bytes())?;
        out.write_all(&0xA280_5140u32.to_be_bytes())?;
    }
    out.write_all(b"COMM")?;
    out.write_all(&comm_len.to_be_bytes())?;
    out.write_all(&channels.to_be_bytes())?;
    out.write_all(&frames32.to_be_bytes())?;
    out.write_all(&(bytes as i16 * 8).to_be_bytes())?;
    out.write_all(&extended(sample_rate))?;
    if let Some(comp) = comp {
        out.write_all(comp)?;
        out.write_all(&[name.len() as u8])?;
        out.write_all(name)?;
        if written & 1 == 1 {
            out.write_all(&[0])?;
        }
    }
    out.write_all(b"SSND")?;
    out.write_all(&(u32::try_from(ssnd_len).map_err(|_| invalid("too long for AIFF"))?).to_be_bytes())?;
    out.write_all(&[0; 8])?; // data offset and block size
    Ok(data_len)
}

/// A whole number as an 80-bit IEEE 754 extended float (AIFF's sample rate).
fn extended(rate: u32) -> [u8; 10] {
    let mut b = [0u8; 10];
    if rate == 0 {
        return b;
    }
    let lz = u64::from(rate).leading_zeros();
    let exp = 16383 + (63 - lz) as u16;
    b[..2].copy_from_slice(&exp.to_be_bytes());
    b[2..].copy_from_slice(&(u64::from(rate) << lz).to_be_bytes());
    b
}

/// The RIFF (or, above `rf64_over`, RF64) header, `fmt ` and (float) `fact`; returns the data
/// size and the file offset the next chunk starts at. `extra` is the bytes of every other chunk
/// (headers and pads included) that follow; the `data` chunk is counted here.
// The eight values are the fields of one save request, and a struct would only move the same eight names.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_header(
    out: &mut impl Write,
    channels: u16,
    sample_rate: u32,
    ty: SampleType,
    frames: u64,
    extra: u64,
    extensible: Option<u32>,
    rf64_over: u64,
) -> io::Result<(u64, u64)> {
    let bytes = ty.bytes() as u64;
    let data_len = frames.checked_mul(u64::from(channels)).and_then(|s| s.checked_mul(bytes)).ok_or_else(|| invalid("WAV too long"))?;
    let float = ty.is_float();
    let fmt_len: u32 = if extensible.is_some() {
        40
    } else if float {
        18
    } else {
        16
    };
    let fact = if float { 12 } else { 0 };
    let riff_len = 4 + (8 + u64::from(fmt_len)) + fact + 8 + data_len + (data_len & 1) + extra;
    let rf64 = riff_len > rf64_over;
    let block_align = channels.checked_mul(bytes as u16).ok_or_else(|| invalid("too many channels"))?;
    if rf64 {
        // ds64 (EBU Tech 3306): RIFF size, data size, sample count (frames), table length.
        out.write_all(b"RF64")?;
        out.write_all(&u32::MAX.to_le_bytes())?;
        out.write_all(b"WAVEds64")?;
        out.write_all(&28u32.to_le_bytes())?;
        out.write_all(&(riff_len + 36).to_le_bytes())?;
        out.write_all(&data_len.to_le_bytes())?;
        out.write_all(&frames.to_le_bytes())?;
        out.write_all(&0u32.to_le_bytes())?;
        out.write_all(b"fmt ")?;
    } else {
        out.write_all(b"RIFF")?;
        out.write_all(&(riff_len as u32).to_le_bytes())?;
        out.write_all(b"WAVEfmt ")?;
    }
    out.write_all(&fmt_len.to_le_bytes())?;
    let format_tag: u16 = if float { 3 } else { 1 };
    out.write_all(&(if extensible.is_some() { 0xFFFEu16 } else { format_tag }).to_le_bytes())?;
    out.write_all(&channels.to_le_bytes())?;
    out.write_all(&sample_rate.to_le_bytes())?;
    let byte_rate = sample_rate.checked_mul(u32::from(block_align)).ok_or_else(|| invalid("sample rate too high"))?;
    out.write_all(&byte_rate.to_le_bytes())?;
    out.write_all(&block_align.to_le_bytes())?;
    out.write_all(&(bytes as u16 * 8).to_le_bytes())?;
    if let Some(mask) = extensible {
        // cbSize 22: valid bits, speaker mask, and the sub-format GUID (the format tag, then
        // the fixed tail of the KSDATAFORMAT_SUBTYPE GUIDs).
        out.write_all(&22u16.to_le_bytes())?;
        out.write_all(&(bytes as u16 * 8).to_le_bytes())?;
        out.write_all(&mask.to_le_bytes())?;
        out.write_all(&format_tag.to_le_bytes())?;
        out.write_all(&[0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71])?;
    } else if float {
        out.write_all(&0u16.to_le_bytes())?;
    }
    if float {
        out.write_all(b"fact")?;
        out.write_all(&4u32.to_le_bytes())?;
        out.write_all(&u32::try_from(frames).unwrap_or(u32::MAX).to_le_bytes())?;
    }
    let pos = if rf64 { 12 + 36 } else { 12 } + 8 + u64::from(fmt_len) + fact;
    Ok((data_len, pos))
}

/// A file size worked out before saving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeEstimate {
    pub bytes: u64,
    /// True for PCM (WAV, AIFF): the size is the file's size, from the header writer itself.
    /// False for FLAC, which depends on the audio, and for MP3, whose constant-bit-rate size
    /// leaves out the frame headers and tags of the real file.
    pub exact: bool,
}

/// Counts what is written to it.
struct Counter(u64);

impl Write for Counter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 += buf.len() as u64;
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The size of a WAV or AIFF save: exact, since it counts the real header writer's output and
/// adds the samples and every chunk a WAV save keeps (the same plan the save writes).
fn pcm_size(doc: &DocState, format: SaveFormat, ty: SampleType, kind: AiffKind) -> io::Result<u64> {
    let (frames, channels, rate) = (doc.len_frames(), doc.channel_count(), doc.sample_rate());
    let mut c = Counter(0);
    match format {
        SaveFormat::Wav => {
            let ch16 = u16::try_from(channels).map_err(|_| invalid("too many channels for WAV"))?;
            // The size the save writes with metadata on (the default; the caller's extra chunks are not counted).
            let (plan, _source) = plan_chunks(doc, ty, true);
            let extra = plan_extra(&plan);
            let mask = crate::channels::usable_mask(doc.source().channel_mask, channels);
            let extensible = (channels > 2 || mask.is_some()).then(|| mask.unwrap_or(0));
            let (data_len, _) = write_header(&mut c, ch16, rate, ty, frames, extra, extensible, no_hooks().rf64_over)?;
            Ok(c.0 + 8 + data_len + (data_len & 1) + extra)
        }
        SaveFormat::Aiff => {
            let ch16 = i16::try_from(channels).map_err(|_| invalid("too many channels for AIFF"))?;
            let marks = doc.markers().to_aiff_mark().len() as u64;
            let data = write_aiff_header(&mut c, ch16, rate, ty, frames, kind, marks)?;
            Ok(c.0 + data + (data & 1) + marks)
        }
        SaveFormat::Flac | SaveFormat::Vorbis | SaveFormat::Mp3 => Err(invalid("not PCM")),
    }
}

/// How big saving `doc` as `format` with `ty` samples would be: exact for WAV and AIFF, an
/// estimate for FLAC (a few evenly spread blocks are really encoded and the rest is scaled from
/// them), and for MP3 the constant-bit-rate size at 192 kbps ([`estimate_mp3_size`]). Errors are
/// what the save would refuse (too long for AIFF, a type FLAC can't hold).
pub fn estimate_size(doc: &DocState, format: SaveFormat, ty: SampleType, kind: AiffKind) -> io::Result<SizeEstimate> {
    let (frames, channels, rate) = (doc.len_frames(), doc.channel_count(), doc.sample_rate());
    if !format.accepts(ty) {
        return Err(invalid(&format!("{} cannot hold {} samples", format.name(), ty.describe())));
    }
    if format == SaveFormat::Mp3 {
        return estimate_mp3_size(doc, Mp3Options::default());
    }
    if format == SaveFormat::Vorbis {
        return Err(invalid("an Ogg Vorbis size is not known until it is encoded"));
    }
    if format != SaveFormat::Flac {
        return Ok(SizeEstimate { bytes: pcm_size(doc, format, ty, kind)?, exact: true });
    }
    let bits = if ty == SampleType::Int16 { 16 } else { 24 };
    let ch8 = check_flac_params(channels, rate, bits, frames)?;
    let cfg = flac_config(rate, ch8, bits as u8);
    let block_size = usize::from(cfg.block_size);
    let mut enc = FlacEncoder::new(cfg).map_err(|e| invalid(&e.to_string()))?;
    let header_len = enc.header(&[]).len() as u64;
    if frames == 0 {
        return Ok(SizeEstimate { bytes: header_len, exact: false });
    }
    let n = frames.min(block_size as u64);
    let spots = 16u64.min(frames / n).max(1);
    let (mut sampled_frames, mut sampled_bytes) = (0u64, 0u64);
    let mut buf = vec![0f32; n as usize];
    for i in 0..spots {
        let at = if spots == 1 { 0 } else { (frames - n) * i / (spots - 1) };
        let mut block = Vec::with_capacity(channels);
        for ch in 0..channels {
            let got = doc.read(ch, at, &mut buf)?;
            block.push(buf[..got].iter().map(|&x| quantize(x, bits)).collect::<Vec<i32>>());
        }
        let refs: Vec<&[i32]> = block.iter().map(Vec::as_slice).collect();
        let encoded = enc.encode(&refs).map_err(|e| invalid(&e.to_string()))?;
        sampled_bytes += encoded.len() as u64;
        sampled_frames += n;
    }
    sampled_bytes += enc.finish().len() as u64;
    let per_frame = sampled_bytes as f64 / sampled_frames as f64;
    Ok(SizeEstimate { bytes: header_len + (per_frame * frames as f64).round() as u64, exact: false })
}

fn flac_config(sample_rate: u32, channels: u8, bits: u8) -> FlacEncoderConfig {
    let mut cfg = FlacEncoderConfig::new(sample_rate, channels, bits);
    // Level 0 skips LPC and stereo search (~3x faster than default level 5, closest to the old encoder).
    cfg.level = 0;
    cfg
}

/// Validates FLAC stream parameters against RFC 9639 / decoder limits before encoding.
fn check_flac_params(channels: usize, sample_rate: u32, bits: u32, frames: u64) -> io::Result<u8> {
    if channels == 0 || channels > 8 {
        return Err(invalid(&format!("FLAC supports 1 to 8 channels, not {channels}")));
    }
    if sample_rate == 0 || sample_rate > 655_350 {
        return Err(invalid(&format!("FLAC cannot store a sample rate of {sample_rate} Hz")));
    }
    if !matches!(bits, 16 | 24) {
        return Err(invalid("FLAC is written as 16 or 24 bit"));
    }
    if frames >= 1u64 << 36 {
        return Err(invalid("too many frames for FLAC"));
    }
    Ok(channels as u8)
}

/// The size of an MP3 save of `doc` with `options` at constant bit rate: bit rate times duration
/// divided by 8, rounded to the nearest byte (`frames · kbps · 125 / rate`). It is an estimate
/// (`exact` is false): the frame headers and tags of the real file are not counted, and the
/// bit rate is not varied. Errors are what the MP3 save would refuse: the sample rate, the
/// channel count or the bit rate. The bit rate is the same for mono and stereo, so the channel
/// count matters only for that check.
pub fn estimate_mp3_size(doc: &DocState, options: Mp3Options) -> io::Result<SizeEstimate> {
    let (frames, channels, rate) = (doc.len_frames(), doc.channel_count(), doc.sample_rate());
    let channels = u16::try_from(channels).map_err(|_| invalid("too many channels for MP3"))?;
    mp3_check(rate, channels, options).map_err(|text| invalid(&text))?;
    // `mp3_check` has accepted the rate, so it is never zero here.
    // Bytes times the rate: frames · kbps · 125, before dividing by the rate.
    let bytes_times_rate = u128::from(frames) * u128::from(options.bitrate_kbps) * 125;
    let bytes = (bytes_times_rate + u128::from(rate) / 2) / u128::from(rate);
    Ok(SizeEstimate { bytes: u64::try_from(bytes).unwrap_or(u64::MAX), exact: false })
}

/// Write `bytes` to `target` with the same care as a WAV save (f117, the session file): a fresh
/// exclusive temporary file beside it (owner-only on Unix when `owner_only`), written, synced to
/// disk, then renamed over the target; the folder is synced after. Any failure removes the
/// temporary file and leaves the target as it was.
pub fn write_file_atomic(target: &Path, bytes: &[u8], owner_only: bool) -> io::Result<()> {
    remove_leftover_temps(target);
    let TempFile { path: tmp, mut file } = TempFile::create(target, owner_only)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    if let Err(e) = written {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp, target) {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        return Err(io::Error::new(e.kind(), format!("could not replace {} ({e}); it is unchanged", target.display())));
    }
    drop(file);
    #[cfg(unix)]
    if let Some(dir) = target.parent().filter(|d| !d.as_os_str().is_empty())
        && let Ok(d) = File::open(dir)
    {
        let _ = d.sync_all(); // best effort: the rename itself is done
    }
    Ok(())
}

/// `x` (full scale ±1) as a `bits`-bit integer, rounded and clamped; NaN is 0.
/// Returns `0` when `bits` is outside `1..=32`.
pub fn quantize(x: f32, bits: u32) -> i32 {
    if !(1..=32).contains(&bits) {
        return 0;
    }
    let scale = (1u64 << (bits - 1)) as f64;
    let x = if x.is_nan() { 0.0 } else { f64::from(x) };
    (x * scale).round().clamp(-scale, scale - 1.0) as i32
}

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg.to_string())
}

fn invalid_err(e: impl fmt::Display) -> io::Error {
    io::Error::other(format!("Vorbis encoder: {e}"))
}

/// Data size in bytes.
fn data_bytes(channels: u16, ty: SampleType, frames: u64) -> io::Result<u64> {
    frames.checked_mul(u64::from(channels)).and_then(|s| s.checked_mul(ty.bytes() as u64)).ok_or_else(|| invalid("file too long"))
}

/// Sony Wave64 header: the `riff` and `wave` GUIDs, a `fmt ` chunk (16 or 18 bytes of
/// WAVEFORMATEX) and the `data` chunk's header. Chunk sizes are 64-bit and include the chunk's
/// own 24-byte header; chunks are padded to 8 bytes (the padding is not in the size).
fn write_w64_header(out: &mut impl Write, channels: u16, sample_rate: u32, ty: SampleType, frames: u64) -> io::Result<u64> {
    let data_len = data_bytes(channels, ty, frames)?;
    let float = ty.is_float();
    let fmt_body: u64 = if float { 18 } else { 16 };
    let fmt_size = 24 + fmt_body;
    let fmt_padded = fmt_size.div_ceil(8) * 8;
    let data_size = 24 + data_len;
    let total = 40 + fmt_padded + data_size.div_ceil(8) * 8;
    out.write_all(&W64_RIFF)?;
    out.write_all(&total.to_le_bytes())?;
    out.write_all(&W64_WAVE)?;
    out.write_all(&W64_FMT)?;
    out.write_all(&fmt_size.to_le_bytes())?;
    let bytes = ty.bytes() as u16;
    let block_align = channels.checked_mul(bytes).ok_or_else(|| invalid("too many channels"))?;
    out.write_all(&(if float { 3u16 } else { 1u16 }).to_le_bytes())?;
    out.write_all(&channels.to_le_bytes())?;
    out.write_all(&sample_rate.to_le_bytes())?;
    let byte_rate = sample_rate.checked_mul(u32::from(block_align)).ok_or_else(|| invalid("sample rate too high"))?;
    out.write_all(&byte_rate.to_le_bytes())?;
    out.write_all(&block_align.to_le_bytes())?;
    out.write_all(&(bytes * 8).to_le_bytes())?;
    if float {
        out.write_all(&0u16.to_le_bytes())?;
    }
    out.write_all(&vec![0u8; (fmt_padded - fmt_size) as usize])?;
    out.write_all(&W64_DATA)?;
    out.write_all(&data_size.to_le_bytes())?;
    Ok(data_len)
}

pub(crate) const W64_RIFF: [u8; 16] = [0x72, 0x69, 0x66, 0x66, 0x2E, 0x91, 0xCF, 0x11, 0xA5, 0xD6, 0x28, 0xDB, 0x04, 0xC1, 0x00, 0x00];
pub(crate) const W64_WAVE: [u8; 16] = [0x77, 0x61, 0x76, 0x65, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A];
pub(crate) const W64_FMT: [u8; 16] = [0x66, 0x6D, 0x74, 0x20, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A];
pub(crate) const W64_DATA: [u8; 16] = [0x64, 0x61, 0x74, 0x61, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A];

/// Apple CAF header: `caff`, a `desc` chunk (linear PCM, big-endian, packed) and the `data`
/// chunk's header with its 4-byte edit count. Sizes are signed 64-bit big-endian.
fn write_caf_header(out: &mut impl Write, channels: u16, sample_rate: u32, ty: SampleType, frames: u64) -> io::Result<u64> {
    let data_len = data_bytes(channels, ty, frames)?;
    let bytes = ty.bytes() as u32;
    out.write_all(b"caff")?;
    out.write_all(&1u16.to_be_bytes())?;
    out.write_all(&0u16.to_be_bytes())?;
    out.write_all(b"desc")?;
    out.write_all(&32i64.to_be_bytes())?;
    out.write_all(&f64::from(sample_rate).to_be_bytes())?;
    out.write_all(b"lpcm")?;
    // Flags: bit 0 float, bit 1 little-endian (not set: big-endian samples).
    out.write_all(&u32::from(ty.is_float()).to_be_bytes())?;
    out.write_all(&(bytes * u32::from(channels)).to_be_bytes())?;
    out.write_all(&1u32.to_be_bytes())?;
    out.write_all(&u32::from(channels).to_be_bytes())?;
    out.write_all(&(bytes * 8).to_be_bytes())?;
    out.write_all(b"data")?;
    let size = i64::try_from(data_len + 4).map_err(|_| invalid("file too long"))?;
    out.write_all(&size.to_be_bytes())?;
    out.write_all(&0u32.to_be_bytes())?;
    Ok(data_len)
}

/// Sun/NeXT AU header (24 bytes, big-endian). The data size is 32-bit: longer is refused.
fn write_au_header(out: &mut impl Write, channels: u16, sample_rate: u32, ty: SampleType, frames: u64) -> io::Result<u64> {
    let data_len = data_bytes(channels, ty, frames)?;
    let size = u32::try_from(data_len).ok().filter(|&n| n != u32::MAX).ok_or_else(|| invalid("too long for an AU file (4 GiB at most)"))?;
    let encoding: u32 = match ty {
        SampleType::Int16 => 3,
        SampleType::Int24 => 4,
        SampleType::Int32 => 5,
        SampleType::Float32 => 6,
        SampleType::Float64 => 7,
    };
    out.write_all(b".snd")?;
    out.write_all(&24u32.to_be_bytes())?;
    out.write_all(&size.to_be_bytes())?;
    out.write_all(&encoding.to_be_bytes())?;
    out.write_all(&sample_rate.to_be_bytes())?;
    out.write_all(&u32::from(channels).to_be_bytes())?;
    Ok(data_len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantize_guards_out_of_range_bits_and_non_finite_samples() {
        assert_eq!(quantize(0.5, 0), 0);
        assert_eq!(quantize(0.5, 33), 0);
        assert_eq!(quantize(0.5, 65), 0);
        assert_eq!(quantize(f32::NAN, 16), 0);
        assert_eq!(quantize(f32::INFINITY, 16), 32_767);
        assert_eq!(quantize(f32::NEG_INFINITY, 16), -32_768);
        assert_eq!(quantize(1.0, 32), i32::MAX);
        assert_eq!(quantize(-1.0, 32), i32::MIN);
    }
}
