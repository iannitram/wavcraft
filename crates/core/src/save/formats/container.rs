//! Container layouts, AIFF variants, and file kind descriptors for saving documents.

use std::path::Path;

use super::SampleType;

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

    pub(in crate::save) fn big_endian(self) -> bool {
        matches!(self, Container::Caf | Container::Au)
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
