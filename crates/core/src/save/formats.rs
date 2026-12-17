//! Format, container, sample type, and option types for saving documents.

use std::fmt;
use std::io;
use std::ops::Range;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use soundcraft_audio_io::SampleFormat;

use crate::dither::DitherSettings;
use crate::doc::edit::ChannelMask;
use crate::doc::{DocState, SourceFormat};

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
    pub(super) fn bytes(self) -> usize {
        match self {
            SampleType::Int16 => 2,
            SampleType::Int24 => 3,
            SampleType::Int32 | SampleType::Float32 => 4,
            SampleType::Float64 => 8,
        }
    }

    pub(super) fn is_float(self) -> bool {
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

    pub(super) fn big_endian(self) -> bool {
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

/// The per-chunk change a [`super::save_wav_transformed`] applies.
pub struct Transform<'a> {
    pub channels: usize,
    pub apply: ApplyFn<'a>,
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
    /// The Save As dither choice, resolved with [`super::save_dither_for`] (A4.4); `None`: the document's own.
    pub dither: Option<DitherSettings>,
}

impl Default for SaveOptions<'_> {
    /// Metadata on, no extra chunks, no cancel, no delay: the same file [`super::save_wav`] writes.
    fn default() -> Self {
        SaveOptions { include_metadata: true, extra_chunks: Vec::new(), cancel: None, block_delay: Duration::ZERO, dither: None }
    }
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
