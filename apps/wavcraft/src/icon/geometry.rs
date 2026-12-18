//! Icon geometry constants, signed-distance field, and alpha-blending helpers.

pub(super) const ICON_SIZE: u32 = 64;

/// Bar geometry `(x, y, width, height, is_accent)` in the 512x512 reference coordinate space,
/// matching `assets/icon.svg`.
pub(super) const BARS: [(f32, f32, f32, f32, bool); 9] = [
    (92.0, 214.0, 24.0, 84.0, false),
    (130.0, 176.0, 24.0, 160.0, false),
    (168.0, 138.0, 24.0, 236.0, false),
    (206.0, 188.0, 24.0, 136.0, false),
    (244.0, 100.0, 24.0, 312.0, true),
    (282.0, 164.0, 24.0, 184.0, false),
    (320.0, 126.0, 24.0, 260.0, false),
    (358.0, 192.0, 24.0, 128.0, false),
    (396.0, 220.0, 24.0, 72.0, false),
];

pub(super) fn rounded_rect_sdf(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let qx = (px - cx).abs() - (w * 0.5 - r);
    let qy = (py - cy).abs() - (h * 0.5 - r);
    let dx = qx.max(0.0);
    let dy = qy.max(0.0);
    (dx * dx + dy * dy).sqrt() + qx.max(qy).min(0.0) - r
}

pub(super) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(super) fn blend(dst: &mut [f32; 4], r: f32, g: f32, b: f32, a: f32) {
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = r * a + dst[0] * inv;
    dst[1] = g * a + dst[1] * inv;
    dst[2] = b * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}
