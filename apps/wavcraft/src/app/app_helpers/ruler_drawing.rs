//! Amplitude and time ruler painters.

use crate::app::*;

/// The amplitude ruler for one lane: marks and numbers on both sides of the centre line, at the
/// current vertical zoom.
pub(in crate::app) fn draw_amp_ruler(painter: &egui::Painter, lane: Rect, scale: AmpScale, zoom: AmpZoom) {
    painter.rect_filled(lane, 0.0, theme::pal().ruler);
    let (mid, half) = (lane.center().y, lane.height() * 0.5 - 2.0);
    let font = egui::FontId::monospace(theme::metrics().text_10);
    let ink = theme::pal().text_dim;
    let ticks: Vec<_> = scale.ticks(zoom, half, 16.0).into_iter().collect();
    let centre_labelled = ticks.iter().any(|t| t.amp == 0.0);
    for tick in ticks {
        let offset = tick.amp * zoom.get() * half;
        for sign in [1.0_f32, -1.0] {
            if tick.amp == 0.0 && sign < 0.0 {
                continue;
            }
            let y = mid - sign * offset;
            // The column is right of the waveform (as in Audition), so the ticks face left.
            painter.line_segment([pos2(lane.left(), y), pos2(lane.left() + 5.0, y)], Stroke::new(1.0, ink));
            let anchor = if y - lane.top() < 6.0 {
                egui::Align2::RIGHT_TOP
            } else if lane.bottom() - y < 6.0 {
                egui::Align2::RIGHT_BOTTOM
            } else {
                egui::Align2::RIGHT_CENTER
            };
            if ruler_labels::amp_label_fits(tick.amp, offset, font.size, centre_labelled) {
                painter.text(pos2(lane.right() - 3.0, y), anchor, scale.label(sign * tick.amp), font.clone(), ink);
            }
        }
    }
    painter.line_segment([pos2(lane.left() + 0.5, lane.top()), pos2(lane.left() + 0.5, lane.bottom())], Stroke::new(1.0, theme::pal().hairline));
}

/// Tick marks and times along the top, at a round step that leaves room for the labels.
pub(in crate::app) fn draw_ruler(
    painter: &egui::Painter,
    rect: Rect,
    view: &Viewport,
    rate: u32,
    fmt: TimeFormat,
    tempo: &Tempo,
    names: &[egui::Rangef],
) {
    let (ground, tick, text) = (theme::pal().ruler, theme::pal().text_faint, theme::pal().text_dim);
    painter.rect_filled(rect, 0.0, ground);
    let seconds_per_px = view.frames_per_px / f64::from(rate.max(1));
    let step = fmt.tick_step_with(seconds_per_px * 110.0, rate, tempo);
    let first = (view.start / f64::from(rate.max(1)) / step).floor() as i64;
    // Fine ticks between the labelled ones, when they are at least 4 px apart (A107).
    let parts = fmt.subdivisions_with(step, rate, tempo);
    let minor_px = step / seconds_per_px.max(1e-12) / f64::from(parts);
    if parts > 1 && minor_px >= 4.0 {
        for k in first * i64::from(parts)..(first + 200) * i64::from(parts) {
            let t = k as f64 * step / f64::from(parts);
            let x = rect.left() + view.x_of(t * f64::from(rate));
            if x > rect.right() {
                break;
            }
            if x < rect.left() || t < 0.0 || k % i64::from(parts) == 0 {
                continue;
            }
            painter.line_segment([pos2(x, rect.bottom() - 3.0), pos2(x, rect.bottom())], Stroke::new(1.0, theme::pal().divider));
        }
    }
    for k in first..first + 200 {
        let t = k as f64 * step;
        let x = rect.left() + view.x_of(t * f64::from(rate));
        if x > rect.right() {
            break;
        }
        if x < rect.left() || t < 0.0 {
            continue;
        }
        painter.line_segment([pos2(x, rect.bottom() - 6.0), pos2(x, rect.bottom())], Stroke::new(1.0, tick));
        let font = egui::FontId::monospace(theme::metrics().text_small);
        let label = painter.layout_no_wrap(fmt.format_tick_with(t, rate, tempo), font, text);
        if !ruler_labels::meets(names, egui::Rangef::new(x + 3.0, x + 3.0 + label.size().x)) {
            painter.galley(pos2(x + 3.0, rect.top() + 3.0), label, text);
        }
    }
}
