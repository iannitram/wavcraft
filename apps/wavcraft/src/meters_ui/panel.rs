//! Bottom Levels panel rendering and meter bar geometry.

use super::MetersUi;
use crate::theme;

use egui::{Align2, FontId, Rect, Sense, Stroke, pos2, vec2};
use wavcraft_core::levels::FLOOR_DB;
use wavcraft_core::meters::levels_scale::{RED_FROM_DB, YELLOW_FROM_DB, bar_fraction};

impl MetersUi {
    /// The bottom panel.
    pub fn panel(&mut self, ui: &mut egui::Ui) {
        let m = theme::metrics();
        let width = ui.available_width();
        let (response, painter) = ui.allocate_painter(vec2(width, m.meter_panel_height), Sense::click());
        let rect = response.rect;
        let (label_w, clip_w, num_w) = (16.0, 18.0, 96.0);
        let bar = Rect::from_min_max(pos2(rect.left() + label_w, rect.top() + 2.0), pos2(rect.right() - clip_w - num_w - 8.0, rect.bottom() - 16.0));
        let font = FontId::proportional(m.text_small);
        let dim = theme::pal().text_dim;
        let x_of = |db: f32| bar_x(bar, db);
        let lane_h = (bar.height() - 3.0) / 2.0;
        let mut reset = false;
        for ch in 0..2 {
            let top = bar.top() + ch as f32 * (lane_h + 3.0);
            let lane = Rect::from_min_size(pos2(bar.left(), top), vec2(bar.width(), lane_h));
            let r = self.levels.reading(ch);
            let rms_db = self.rms.reading(ch).rms_db;
            painter.text(pos2(rect.left() + 2.0, lane.center().y), Align2::LEFT_CENTER, if ch == 0 { "L" } else { "R" }, font.clone(), dim);
            painter.rect_filled(lane, 1.0, theme::pal().meter_track);
            paint_bar(&painter, lane, r.level_db);
            if let Some(rms_rect) = rms_bar_rect(lane, rms_db) {
                painter.rect_filled(rms_rect, 0.0, theme::pal().accent);
            }
            if r.hold_db > FLOOR_DB {
                let x = x_of(r.hold_db);
                painter.line_segment([pos2(x, lane.top()), pos2(x, lane.bottom())], Stroke::new(2.0, theme::pal().text_strong));
            }
            let clip = Rect::from_min_size(pos2(bar.right() + m.space_s, top), vec2(clip_w, lane_h));
            painter.rect_filled(clip, 2.0, if r.clipped { theme::pal().alert } else { theme::pal().meter_track });
            if r.clipped {
                painter.text(clip.center(), Align2::CENTER_CENTER, "!", font.clone(), theme::pal().white);
            }
            let peak_txt = if r.hold_db > FLOOR_DB { format!("{:.1}", r.hold_db) } else { "-inf".to_string() };
            let rms_txt = if rms_db > FLOOR_DB { format!("{rms_db:.1}") } else { "-inf".to_string() };
            let text = format!("{peak_txt} / {rms_txt}");
            painter.text(pos2(rect.right() - 2.0, lane.center().y), Align2::RIGHT_CENTER, text, font.clone(), dim);
            if response.clicked()
                && response.interact_pointer_pos().is_some_and(|p| p.x >= clip.left() - 2.0 && clip.expand2(vec2(m.space_xs, m.space_s)).contains(p))
            {
                reset = true;
            }
        }
        // A scale under the bars, every 6 dB.
        let mut db = FLOOR_DB;
        while db <= 0.0 {
            let x = x_of(db);
            painter.line_segment([pos2(x, bar.bottom() + 1.0), pos2(x, bar.bottom() + 4.0)], Stroke::new(1.0, dim));
            painter.text(pos2(x, bar.bottom() + 5.0), Align2::CENTER_TOP, format!("{db:.0}"), FontId::proportional(m.text_9), dim);
            db += 6.0;
        }
        if response.clicked() && !reset {
            // A click anywhere else on the panel clears the lights too (Audition: click the meter).
            reset = true;
        }
        if reset {
            self.levels.reset_clip();
        }
        response.on_hover_text("Peak and RMS levels, dBFS (peak / RMS). Click to clear the clip lights.");
    }
}

/// The x position of a level of `db` dBFS along a lane: the one place dB becomes x.
pub(super) fn bar_x(lane: Rect, db: f32) -> f32 {
    lane.left() + lane.width() * bar_fraction(db)
}

/// Inner bar rectangle for the RMS reading inside a peak `lane`. Returns `None` at or below the
/// meter floor (or for non-finite values).
pub(super) fn rms_bar_rect(lane: Rect, rms_db: f32) -> Option<Rect> {
    if !rms_db.is_finite() || rms_db <= FLOOR_DB {
        return None;
    }
    let right = bar_x(lane, rms_db);
    if right <= lane.left() {
        return None;
    }
    let inset = (lane.height() * 0.25).clamp(1.0, (lane.height() * 0.45).max(1.0));
    let top = lane.top() + inset;
    let bottom = lane.bottom() - inset;
    (bottom > top).then(|| Rect::from_min_max(pos2(lane.left(), top), pos2(right, bottom)))
}

fn paint_bar(painter: &egui::Painter, lane: Rect, level_db: f32) {
    if level_db <= FLOOR_DB {
        return;
    }
    // Segments up to the yellow and red crossovers and 0 dBFS, each in its colour, cut at the level.
    let stops =
        [(FLOOR_DB, YELLOW_FROM_DB, theme::pal().ok), (YELLOW_FROM_DB, RED_FROM_DB, theme::pal().caution), (RED_FROM_DB, 0.0, theme::pal().alert)];
    for (from, to, color) in stops {
        if level_db > from {
            let seg = Rect::from_min_max(pos2(bar_x(lane, from), lane.top()), pos2(bar_x(lane, level_db.min(to)), lane.bottom()));
            painter.rect_filled(seg, 0.0, color);
        }
    }
}
