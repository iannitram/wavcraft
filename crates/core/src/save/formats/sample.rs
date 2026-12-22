//! Sample format types for saving documents.

use soundcraft_audio_io::SampleFormat;

use crate::doc::SourceFormat;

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
    pub(in crate::save) fn bytes(self) -> usize {
        match self {
            SampleType::Int16 => 2,
            SampleType::Int24 => 3,
            SampleType::Int32 | SampleType::Float32 => 4,
            SampleType::Float64 => 8,
        }
    }

    /// How many bits of precision the type holds, for comparing depths.
    pub(in crate::save) fn depth(self) -> u32 {
        match self {
            SampleType::Int16 => 16,
            SampleType::Int24 => 24,
            SampleType::Int32 => 32,
            SampleType::Float32 | SampleType::Float64 => 64,
        }
    }

    pub(in crate::save) fn is_float(self) -> bool {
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
