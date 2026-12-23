//! WCAG contrast between two opaque colours, and the waveform's channel colours darkened where
//! the ground is light.

use egui::Color32;

/// The least contrast a graphic needs against its ground (WCAG 1.4.11).
const GRAPHIC: f32 = 3.0;

/// The WCAG relative luminance of an opaque colour.
fn luminance(c: Color32) -> f32 {
    let linear = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

/// The WCAG contrast ratio of two opaque colours, 1 to 21.
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `preferred` where it stands 3:1 against `ground`, else `otherwise`: an accent or text colour
/// made for light chrome, drawn on a dark well (Classic).
pub fn ink_on(ground: Color32, preferred: Color32, otherwise: Color32) -> Color32 {
    if contrast_ratio(preferred, ground) >= GRAPHIC { preferred } else { otherwise }
}

/// The channel colour `rgb` as drawn on `ground`: unchanged on a dark ground, darkened on a
/// light one until it stands 3:1 against it.
pub fn wave_on(ground: Color32, rgb: [u8; 3]) -> [u8; 3] {
    // Above this a ground is light: black stands further off it than white does.
    if luminance(ground) < 0.18 {
        return rgb;
    }
    let shade = |step: u16| rgb.map(|v| (u16::from(v) * (25 - step) / 25) as u8);
    (0..25).map(shade).find(|c| contrast_ratio(Color32::from_rgb(c[0], c[1], c[2]), ground) >= GRAPHIC).unwrap_or([0, 0, 0])
}
