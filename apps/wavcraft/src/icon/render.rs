//! 64x64 RGBA waveform icon rasterizer matching `assets/icon.svg`.

use super::geometry::{BARS, ICON_SIZE, blend, lerp, rounded_rect_sdf};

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
