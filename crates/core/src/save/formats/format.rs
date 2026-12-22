//! File format definitions and Vorbis quality constants for saving documents.

use std::path::Path;

use super::SampleType;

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
    /// channels or an unsupported bitrate are refused with [`super::SaveError::Unsupported`]. The sample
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

    /// Whether a file in this format holds samples of a chosen type (MP3 and Ogg Vorbis do not).
    pub fn has_sample_type(self) -> bool {
        !matches!(self, SaveFormat::Vorbis | SaveFormat::Mp3)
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
