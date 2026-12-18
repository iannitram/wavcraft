//! Math, gain, colour, pan, and format conversion helpers for SESX 1.9 sessions.

use std::path::Path;

use soundcraft_audio_io::FileFormat;
use soundcraft_model::{AutomationMode, BitDepthSetting, ChannelFormat, Fade, FadeShape};

/// Convert linear amplitude gain (1.0 = 0 dB) to dB, floored at -144 dB.
pub fn linear_to_db(gain: f64) -> f32 {
    if !gain.is_finite() || gain <= 1e-7 { -144.0 } else { (20.0 * gain.log10() as f32).clamp(-144.0, 24.0) }
}

/// Convert dB to linear amplitude gain (0 dB = 1.0, <= -144 dB = 0.0).
pub fn db_to_linear(db: f32) -> f64 {
    if !db.is_finite() || db <= -144.0 { 0.0 } else { 10f64.powf(f64::from(db.clamp(-144.0, 24.0)) / 20.0) }
}

/// Convert normalized SESX envelope volume keyframe value (`0..1`, unity ~0.65, +15 dB = 1.0) to dB.
pub(super) fn sesx_env_norm_to_db(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.0001 {
        return -144.0;
    }
    // SESX envelopes place unity (0 dB) at 0.65: linear dB above up to +15 dB, quadratic amplitude taper below.
    if v >= 0.65 {
        ((v - 0.65) / 0.35 * 15.0).clamp(0.0, 15.0)
    } else {
        let ratio = v / 0.65;
        (20.0 * (ratio * ratio).log10()).clamp(-144.0, 0.0)
    }
}

/// Convert HSV hue in degrees (`0..360`) to a balanced studio track RGB colour.
pub fn hue_to_rgb(hue_deg: f32) -> [u8; 3] {
    let h = hue_deg.rem_euclid(360.0);
    let s = 0.56f32;
    let v = 0.84f32;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [((r1 + m) * 255.0).round() as u8, ((g1 + m) * 255.0).round() as u8, ((b1 + m) * 255.0).round() as u8]
}

/// Convert an RGB colour to an HSV hue in degrees (`0..360`), or `-1.0` for neutral grays.
pub fn rgb_to_hue([r, g, b]: [u8; 3]) -> f32 {
    let (rf, gf, bf) = (f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let d = max - min;
    if d < 0.02 {
        return -1.0;
    }
    let h = if (max - rf).abs() < 1e-6 {
        60.0 * (((gf - bf) / d).rem_euclid(6.0))
    } else if (max - gf).abs() < 1e-6 {
        60.0 * ((bf - rf) / d + 2.0)
    } else {
        60.0 * ((rf - gf) / d + 4.0)
    };
    h.rem_euclid(360.0)
}

/// Map SESX pan (`-100..+100`) into `soundcraft-model` per-channel panners.
///
/// For stereo tracks, center (`0`) preserves full stereo separation (`[-1.0, 1.0]`), while left/right
/// balance collapses the opposite channel toward center so `(pan[0] + pan[1]) * 0.5 == p`.
pub(super) fn pan_sesx_to_model(pan_pct: f32, format: ChannelFormat) -> Vec<f32> {
    let p = if pan_pct.is_finite() { (pan_pct / 100.0).clamp(-1.0, 1.0) } else { 0.0 };
    match format {
        ChannelFormat::Mono => vec![p],
        ChannelFormat::Stereo => {
            if p < 0.0 {
                vec![-1.0, (1.0 + 2.0 * p).clamp(-1.0, 1.0)]
            } else {
                vec![(-1.0 + 2.0 * p).clamp(-1.0, 1.0), 1.0]
            }
        }
        _ => Vec::new(),
    }
}

/// Extract SESX pan (`-100..+100`) from `soundcraft-model` per-channel panners.
pub(super) fn pan_model_to_sesx(pan: &[f32]) -> f32 {
    let norm = if pan.len() >= 2 { (pan[0] + pan[1]) * 0.5 } else { pan.first().copied().unwrap_or(0.0) };
    (norm.clamp(-1.0, 1.0) * 100.0).clamp(-100.0, 100.0)
}

/// Map a SESX `audioChannelType` string (`mono`, `stereo`, `fivePointOne`) to a `ChannelFormat`.
pub(super) fn channel_format_from_sesx(s: &str) -> ChannelFormat {
    match s.trim().to_ascii_lowercase().as_str() {
        "mono" => ChannelFormat::Mono,
        "fivepointone" | "5.1" => ChannelFormat::Surround51,
        _ => ChannelFormat::Stereo,
    }
}

/// Serialize a `ChannelFormat` into its SESX `audioChannelType` attribute value.
pub(super) fn channel_format_to_sesx(f: ChannelFormat) -> &'static str {
    match f {
        ChannelFormat::Mono => "mono",
        ChannelFormat::Surround51 => "fivePointOne",
        _ => "stereo",
    }
}

/// Map a SESX `bitDepth` attribute string (`16`, `24`, or `32`) to a `BitDepthSetting`.
pub(super) fn bit_depth_from_sesx(s: &str) -> BitDepthSetting {
    match s.trim() {
        "16" => BitDepthSetting::Int16,
        "24" => BitDepthSetting::Int24,
        _ => BitDepthSetting::Float32,
    }
}

/// Serialize a `BitDepthSetting` into its SESX `bitDepth` attribute string.
pub(super) fn bit_depth_to_sesx(d: BitDepthSetting) -> &'static str {
    match d {
        BitDepthSetting::Int16 => "16",
        BitDepthSetting::Int24 => "24",
        BitDepthSetting::Float32 => "32",
    }
}

/// Map a SESX numeric `automationMode` code (`0`..`4`) to an `AutomationMode`.
pub(super) fn auto_mode_from_sesx(s: &str) -> AutomationMode {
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
pub(super) fn auto_mode_to_sesx(m: AutomationMode) -> &'static str {
    match m {
        AutomationMode::Off => "0",
        AutomationMode::Read => "1",
        AutomationMode::Write => "2",
        AutomationMode::Latch => "3",
        AutomationMode::Touch | AutomationMode::TouchLatch | AutomationMode::Trim => "4",
    }
}

/// Construct a `Fade` from SESX `startPoint`, `endPoint`, curve `type`, and `shape` percentage.
pub(super) fn fade_from_sesx(start: i64, end: i64, kind: &str, shape: i32) -> Fade {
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
pub(super) fn fade_type_to_sesx(shape: FadeShape) -> &'static str {
    match shape {
        FadeShape::Linear => "lin",
        FadeShape::SCurve | FadeShape::EqualPower => "cos",
        FadeShape::Logarithmic | FadeShape::Exponential => "log",
    }
}

/// Choose the SESX `mediaHandler` identifier corresponding to an audio file's extension.
pub(super) fn media_handler_for_path(path: &Path) -> &'static str {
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
pub(super) fn file_format_for_path(path: &Path) -> FileFormat {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "flac" => FileFormat::Flac,
        "aif" | "aiff" => FileFormat::Aiff,
        "mp3" => FileFormat::Mp3,
        "ogg" => FileFormat::Ogg,
        _ => FileFormat::Wav,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_hue_and_pan_conversions_round_trip() {
        for db in [-48.0f32, -12.0, -6.0, 0.0, 3.5, 12.0] {
            let lin = db_to_linear(db);
            assert!((linear_to_db(lin) - db).abs() < 0.01, "{db} -> {lin} -> {}", linear_to_db(lin));
        }
        assert_eq!(linear_to_db(0.0), -144.0);
        assert_eq!(db_to_linear(-144.0), 0.0);

        for hue in [0.0f32, 45.0, 120.0, 180.0, 240.0, 310.0] {
            let rgb = hue_to_rgb(hue);
            let back = rgb_to_hue(rgb);
            let diff = ((back - hue + 540.0).rem_euclid(360.0) - 180.0).abs();
            assert!(diff < 2.0, "{hue} -> {rgb:?} -> {back}");
        }

        assert_eq!(pan_sesx_to_model(0.0, ChannelFormat::Stereo), vec![-1.0, 1.0]);
        assert!((pan_model_to_sesx(&pan_sesx_to_model(-60.0, ChannelFormat::Stereo)) + 60.0).abs() < 0.01);
        assert!((pan_model_to_sesx(&pan_sesx_to_model(35.0, ChannelFormat::Stereo)) - 35.0).abs() < 0.01);
    }
}
