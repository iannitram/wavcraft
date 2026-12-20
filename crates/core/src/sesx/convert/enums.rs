//! Enum, fade, and media-handler mapping helpers between SESX 1.9 XML attributes and model types.

use std::path::Path;

use soundcraft_audio_io::FileFormat;
use soundcraft_model::{AutomationMode, BitDepthSetting, ChannelFormat, Fade, FadeShape};

/// Map a SESX `audioChannelType` string (`mono`, `stereo`, `fivePointOne`) to a `ChannelFormat`.
pub(in crate::sesx) fn channel_format_from_sesx(s: &str) -> ChannelFormat {
    match s.trim().to_ascii_lowercase().as_str() {
        "mono" => ChannelFormat::Mono,
        "fivepointone" | "5.1" => ChannelFormat::Surround51,
        _ => ChannelFormat::Stereo,
    }
}

/// Serialize a `ChannelFormat` into its SESX `audioChannelType` attribute value.
pub(in crate::sesx) fn channel_format_to_sesx(f: ChannelFormat) -> &'static str {
    match f {
        ChannelFormat::Mono => "mono",
        ChannelFormat::Surround51 => "fivePointOne",
        _ => "stereo",
    }
}

/// Map a SESX `bitDepth` attribute string (`16`, `24`, or `32`) to a `BitDepthSetting`.
pub(in crate::sesx) fn bit_depth_from_sesx(s: &str) -> BitDepthSetting {
    match s.trim() {
        "16" => BitDepthSetting::Int16,
        "24" => BitDepthSetting::Int24,
        _ => BitDepthSetting::Float32,
    }
}

/// Serialize a `BitDepthSetting` into its SESX `bitDepth` attribute string.
pub(in crate::sesx) fn bit_depth_to_sesx(d: BitDepthSetting) -> &'static str {
    match d {
        BitDepthSetting::Int16 => "16",
        BitDepthSetting::Int24 => "24",
        BitDepthSetting::Float32 => "32",
    }
}

/// Map a SESX numeric `automationMode` code (`0`..`4`) to an `AutomationMode`.
pub(in crate::sesx) fn auto_mode_from_sesx(s: &str) -> AutomationMode {
    match s.trim() {
        "0" => AutomationMode::Off,
        "1" => AutomationMode::Read,
        "2" => AutomationMode::Write,
        "3" => AutomationMode::Latch,
        "4" => AutomationMode::Touch,
        _ => AutomationMode::Read,
    }
}

/// Serialize an `AutomationMode` into its SESX numeric `automationMode` code.
pub(in crate::sesx) fn auto_mode_to_sesx(m: AutomationMode) -> &'static str {
    match m {
        AutomationMode::Off => "0",
        AutomationMode::Read => "1",
        AutomationMode::Write => "2",
        AutomationMode::Latch => "3",
        AutomationMode::Touch | AutomationMode::TouchLatch | AutomationMode::Trim => "4",
    }
}

/// Construct a `Fade` from SESX `startPoint`, `endPoint`, curve `type`, and `shape` percentage.
pub(in crate::sesx) fn fade_from_sesx(start: i64, end: i64, kind: &str, shape: i32) -> Fade {
    let len = end.saturating_sub(start).max(0);
    let fade_shape = match kind.trim().to_ascii_lowercase().as_str() {
        "lin" | "linear" => FadeShape::Linear,
        "cos" | "cosine" | "scurve" => FadeShape::SCurve,
        _ => FadeShape::Logarithmic,
    };
    let curvature = (shape as f32 / 100.0).clamp(-1.0, 1.0);
    Fade { len, shape: fade_shape, curvature }
}

/// Serialize a `FadeShape` into its SESX fade `type` string (`lin`, `cos`, or `log`).
pub(in crate::sesx) fn fade_type_to_sesx(shape: FadeShape) -> &'static str {
    match shape {
        FadeShape::Linear => "lin",
        FadeShape::SCurve | FadeShape::EqualPower => "cos",
        FadeShape::Logarithmic | FadeShape::Exponential => "log",
    }
}

/// Choose the SESX `mediaHandler` identifier corresponding to an audio file's extension.
pub(in crate::sesx) fn media_handler_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "mp3" => "AmioMp3",
        "flac" => "AmioFlac",
        "aif" | "aiff" => "AmioAiff",
        "ogg" => "AmioVorbis",
        "m4a" | "mp4" | "aac" => "AmioM4a",
        _ => "AmioWav",
    }
}

/// Infer a `FileFormat` from an audio file path's extension, defaulting to `FileFormat::Wav`.
pub(in crate::sesx) fn file_format_for_path(path: &Path) -> FileFormat {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "flac" => FileFormat::Flac,
        "aif" | "aiff" => FileFormat::Aiff,
        "mp3" => FileFormat::Mp3,
        "ogg" => FileFormat::Ogg,
        _ => FileFormat::Wav,
    }
}
