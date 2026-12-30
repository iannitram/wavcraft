//! Shared editor frame geometry and per-frame layout context builder.

use crate::app::*;

/// Computed layout rectangles, colours, and document metadata for one editor frame.
pub(in crate::app) struct EditorCtx {
    pub(in crate::app) full: Rect,
    pub(in crate::app) rect: Rect,
    pub(in crate::app) amp_col: Rect,
    pub(in crate::app) ruler_rect: Rect,
    pub(in crate::app) body: Rect,
    pub(in crate::app) spectrum_zone: Option<Rect>,
    pub(in crate::app) freq_ruler: Option<Rect>,
    pub(in crate::app) amp_ruler: Rect,
    pub(in crate::app) width: f32,
    pub(in crate::app) frames: usize,
    pub(in crate::app) rate: u32,
    pub(in crate::app) channels: usize,
    pub(in crate::app) ground: Color32,
    pub(in crate::app) selection_colour: Color32,
    pub(in crate::app) cursor_colour: Color32,
    pub(in crate::app) playhead_colour: Color32,
    pub(in crate::app) chnames: Vec<String>,
}

impl EditorCtx {
    /// Convert a pointer position to a frame index (respecting frame snapping).
    pub(in crate::app) fn frame_at(&self, view: &Viewport, pos: Pos2, snap_fmt: TimeFormat, snap_on: bool) -> usize {
        let frame = view.frame_at(pos.x - self.rect.left()).clamp(0.0, self.frames as f64).round() as usize;
        if snap_on { snap_fmt.snap_to_frame(frame, self.rate, self.frames) } else { frame }
    }

    /// True when `pos` lies inside the frequency ruler strip.
    pub(in crate::app) fn over_freq_ruler(&self, pos: Pos2) -> bool {
        self.freq_ruler.is_some_and(|r| r.contains(pos))
    }

    /// Normalized `(0 bottom..1 top, height)` inside the spectral lane at `y`.
    pub(in crate::app) fn lane_at(&self, y: f32) -> (f32, f32) {
        self.spectrum_zone.map_or((0.5, 1.0), |a| {
            let ch = (((y - a.top()) / (a.height() / self.channels as f32)).floor().max(0.0) as usize).min(self.channels - 1);
            let l = lane(a, ch, self.channels).shrink2(vec2(0.0, theme::metrics().line_width));
            (((l.bottom() - y) / l.height().max(1.0)).clamp(0.0, 1.0), l.height().max(1.0))
        })
    }
}

impl WaveApp {
    /// Build frame geometry and colours for the active document.
    pub(in crate::app) fn editor_build_ctx(&mut self, full: Rect, frames: usize, rate: u32, channels: usize) -> EditorCtx {
        let c = &self.settings.colors;
        let ground = c.background.map_or(theme::pal().background, |[r, g, b]| theme::rgb(r, g, b));
        let rgb = |o: Option<[u8; 3]>, d: Color32| o.map_or(d, |[r, g, b]| theme::rgb(r, g, b));
        let (selection_colour, cursor_colour, playhead_colour) = (
            c.selection.map_or(theme::pal().selection, |[r, g, b]| theme::rgba(r, g, b, 90)),
            rgb(c.cursor, theme::pal().cursor),
            rgb(c.playhead, theme::pal().playhead),
        );
        let amp_col = Rect::from_min_max(pos2(full.right() - theme::metrics().amp_ruler_width, full.top()), full.max);
        let rect = Rect::from_min_max(full.min, pos2(amp_col.left(), full.bottom()));
        let chnames = self.editor.as_ref().map(|e| e.history.current().source().meta.chnames.clone()).unwrap_or_default();
        let width = rect.width().max(1.0);
        self.editor_width = width;
        if self.fit_on_next_frame {
            self.view = Viewport::fit(frames, width);
            self.fit_on_next_frame = false;
        }
        let ruler_rect = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + theme::metrics().ruler_height));
        let body = Rect::from_min_max(pos2(rect.left(), ruler_rect.bottom()), rect.max);
        let spectrum_zone = match (self.editor_shows("waveform"), self.editor_shows("spectral")) {
            (true, true) => {
                Some(Rect::from_min_max(pos2(body.left(), body.top() + body.height() * self.settings.spec_split_pct as f32 / 100.0), body.max))
            }
            (false, true) => Some(body),
            _ => None,
        };
        let freq_ruler = spectrum_zone.map(|a| Rect::from_x_y_ranges(amp_col.x_range(), a.y_range()));
        let amp_ruler = spectrum_zone.map_or(amp_col, |a| Rect::from_min_max(amp_col.min, pos2(amp_col.right(), a.top().max(amp_col.top()))));
        EditorCtx {
            full,
            rect,
            amp_col,
            ruler_rect,
            body,
            spectrum_zone,
            freq_ruler,
            amp_ruler,
            width,
            frames,
            rate,
            channels,
            ground,
            selection_colour,
            cursor_colour,
            playhead_colour,
            chnames,
        }
    }
}
