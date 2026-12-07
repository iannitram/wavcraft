//! Runtime window icon and desktop application ID (`S5.3`).
//!
//! Renders the WavCraft rounded-square waveform icon in pure safe Rust so every build carries its
//! window/taskbar icon without adding an image-decoder build or runtime dependency, and exposes
//! [`APP_ID`] for Wayland/KDE taskbar matching (`app.wavcraft.WavCraft`).

/// Reverse-DNS desktop & Wayland application ID (`app.wavcraft.WavCraft`).
pub const APP_ID: &str = "app.wavcraft.WavCraft";

const ICON_SIZE: u32 = 64;

/// Bar geometry `(x, y, width, height, is_accent)` in the 512x512 reference coordinate space,
/// matching `assets/icon.svg`.
const BARS: [(f32, f32, f32, f32, bool); 9] = [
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

fn rounded_rect_sdf(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let qx = (px - cx).abs() - (w * 0.5 - r);
    let qy = (py - cy).abs() - (h * 0.5 - r);
    let dx = qx.max(0.0);
    let dy = qy.max(0.0);
    (dx * dx + dy * dy).sqrt() + qx.max(qy).min(0.0) - r
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn blend(dst: &mut [f32; 4], r: f32, g: f32, b: f32, a: f32) {
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = r * a + dst[0] * inv;
    dst[1] = g * a + dst[1] * inv;
    dst[2] = b * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

/// Renders the 64x64 RGBA window icon matching `assets/icon.svg`.
pub fn window_icon() -> egui::IconData {
    let size = ICON_SIZE as usize;
    let scale = 512.0 / ICON_SIZE as f32;
    let aa = scale * 0.75;
    let mut rgba = vec![0u8; size * size * 4];

    for py in 0..size {
        let vy = (py as f32 + 0.5) * scale;
        for px in 0..size {
            let vx = (px as f32 + 0.5) * scale;
            let mut pixel = [0.0f32; 4];

            let d_outer = rounded_rect_sdf(vx, vy, 20.0, 20.0, 472.0, 472.0, 104.0);
            if d_outer < aa {
                let cov = ((aa - d_outer) / (2.0 * aa)).clamp(0.0, 1.0);
                let t = ((vx + vy) / 1024.0).clamp(0.0, 1.0);
                if d_outer > -10.0 {
                    blend(&mut pixel, 46.0, 59.0, 85.0, cov);
                } else {
                    blend(&mut pixel, lerp(23.0, 31.0, t), lerp(28.0, 40.0, t), lerp(40.0, 59.0, t), cov);
                }
            }

            let d_line = rounded_rect_sdf(vx, vy, 64.0, 252.0, 384.0, 8.0, 4.0);
            if d_line < aa {
                let cov = ((aa - d_line) / (2.0 * aa)).clamp(0.0, 1.0);
                blend(&mut pixel, 40.0, 88.0, 91.0, cov);
            }

            let yt = ((vy - 100.0) / 312.0).clamp(0.0, 1.0);
            for &(bx, by, bw, bh, accent) in &BARS {
                let d_bar = rounded_rect_sdf(vx, vy, bx, by, bw, bh, bw * 0.5);
                if d_bar < aa {
                    let cov = ((aa - d_bar) / (2.0 * aa)).clamp(0.0, 1.0);
                    if accent {
                        blend(&mut pixel, 242.0, 169.0, 59.0, cov);
                    } else {
                        blend(&mut pixel, lerp(92.0, 43.0, yt), lerp(230.0, 181.0, yt), lerp(200.0, 152.0, yt), cov);
                    }
                }
            }

            let idx = (py * size + px) * 4;
            rgba[idx] = pixel[0].round().clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = pixel[1].round().clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = pixel[2].round().clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = (pixel[3] * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    egui::IconData { rgba, width: ICON_SIZE, height: ICON_SIZE }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_id_matches_desktop_entry() {
        assert_eq!(APP_ID, "app.wavcraft.WavCraft");
    }

    #[test]
    fn window_icon_has_expected_dimensions_and_content() {
        let icon = window_icon();
        assert_eq!((icon.width, icon.height), (64, 64));
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
        // Corner pixel is transparent; center pixel hits the accent waveform bar.
        assert_eq!(icon.rgba[3], 0);
        let center = (32 * 64 + 32) * 4;
        assert_eq!(icon.rgba[center + 3], 255);
        assert!(icon.rgba[center] > 200, "expected amber accent center, got {:?}", &icon.rgba[center..center + 4]);
    }
}
