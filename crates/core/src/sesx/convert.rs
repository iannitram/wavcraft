//! Math, gain, colour, pan, and format conversion helpers for SESX 1.9 sessions.

mod enums;

use soundcraft_model::ChannelFormat;

pub(super) use self::enums::{
    auto_mode_from_sesx, auto_mode_to_sesx, bit_depth_from_sesx, bit_depth_to_sesx, channel_format_from_sesx, channel_format_to_sesx, fade_from_sesx,
    fade_type_to_sesx, file_format_for_path, media_handler_for_path,
};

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
