use super::{MAX_PX_PER_FRAME, Viewport, fit_scale};

impl Viewport {
    /// Zoom by `factor` (above 1 zooms in) keeping the frame under pixel `anchor_x` where it is.
    pub fn zoom_at(&mut self, factor: f64, anchor_x: f32, width_px: f32, total_frames: usize) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let anchor = self.frame_at(anchor_x);
        let widest = fit_scale(total_frames, width_px);
        self.frames_per_px = (self.frames_per_px / factor).clamp((1.0 / MAX_PX_PER_FRAME).min(widest), widest);
        self.start = anchor - self.frames_per_px * f64::from(anchor_x);
        self.clamp(width_px, total_frames);
    }

    /// Scroll by `dx_px` pixels (positive moves later in the file).
    pub fn scroll_by(&mut self, dx_px: f32, width_px: f32, total_frames: usize) {
        if dx_px.is_finite() {
            self.start += self.frames_per_px * f64::from(dx_px);
        }
        self.clamp(width_px, total_frames);
    }

    /// The Zoom tool's click: zoom in (or out, with `out`) by 2x around `frame`, which stays
    /// where it is on screen.
    pub fn zoom_click(&mut self, frame: f64, out: bool, width_px: f32, total_frames: usize) {
        let anchor_x = self.x_of(frame).clamp(0.0, width_px.max(0.0));
        let factor = if out { 0.5 } else { 2.0 };
        self.zoom_at(factor, anchor_x, width_px, total_frames);
    }

    /// Fill the view with the range between frames `a` and `b` (either order), as the Zoom
    /// tool's drag and a right-drag in the ruler do. A range too small to show at the closest
    /// zoom is centred at that zoom; an empty or non-finite range changes nothing.
    pub fn zoom_to_range(&mut self, a: f64, b: f64, width_px: f32, total_frames: usize) {
        if !a.is_finite() || !b.is_finite() || a == b {
            return;
        }
        let (lo, hi) = (a.min(b).max(0.0), a.max(b).min(total_frames as f64));
        if hi <= lo {
            return;
        }
        let width = f64::from(width_px.max(1.0));
        let closest = 1.0 / MAX_PX_PER_FRAME;
        let scale = ((hi - lo) / width).max(closest);
        self.frames_per_px = scale;
        self.start = (lo + hi) * 0.5 - scale * width * 0.5;
        self.clamp(width_px, total_frames);
    }

    /// The Hand tool and middle-button drag: the picture follows the pointer, so dragging right
    /// by `dx_px` shows earlier audio.
    pub fn drag_by(&mut self, dx_px: f32, width_px: f32, total_frames: usize) {
        self.scroll_by(-dx_px, width_px, total_frames);
    }

    /// Scroll just enough to bring `frame` on screen, leaving a small margin.
    pub fn reveal(&mut self, frame: f64, width_px: f32, total_frames: usize) {
        let margin = self.frames_per_px * f64::from(width_px) * 0.1;
        if frame < self.start {
            self.start = frame - margin;
        } else if frame > self.end(width_px) {
            self.start = frame + margin - self.frames_per_px * f64::from(width_px);
        }
        self.clamp(width_px, total_frames);
    }

    /// Move the left edge to `frame`, keeping the zoom.
    pub fn set_start(&mut self, frame: usize, width_px: f32, total_frames: usize) {
        self.start = frame as f64;
        self.clamp(width_px, total_frames);
    }

    /// Move the view so its right edge is at `frame`, keeping the zoom.
    pub fn set_end(&mut self, frame: usize, width_px: f32, total_frames: usize) {
        self.start = frame as f64 - self.frames_per_px * f64::from(width_px.max(1.0));
        self.clamp(width_px, total_frames);
    }

    /// Zoom so the view covers `frames`, keeping the left edge (the zoom limits apply).
    pub fn set_duration(&mut self, frames: usize, width_px: f32, total_frames: usize) {
        self.frames_per_px = frames.max(1) as f64 / f64::from(width_px.max(1.0));
        self.clamp(width_px, total_frames);
    }

    /// Show the frames `[start, end)` across `width_px` pixels (clamped to the file and to the
    /// closest zoom). Bad numbers leave the view as it was.
    pub fn set_range(&mut self, start: f64, end: f64, width_px: f32, total_frames: usize) {
        if !start.is_finite() || !end.is_finite() || end <= start {
            return;
        }
        self.frames_per_px = (end - start) / f64::from(width_px.max(1.0));
        self.start = start;
        self.clamp(width_px, total_frames);
    }

    /// Zoom by `factor` (above 1 zooms in) keeping `frame` where it is on screen. A frame that
    /// is off screen is first brought to the middle.
    pub fn zoom_around_frame(&mut self, factor: f64, frame: f64, width_px: f32, total_frames: usize) {
        if !frame.is_finite() || !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let width = width_px.max(1.0);
        let mut x = self.x_of(frame);
        if !(0.0..=width).contains(&x) {
            self.start = frame - self.frames_per_px * f64::from(width) * 0.5;
            x = width * 0.5;
        }
        self.zoom_at(factor, x, width, total_frames);
    }

    /// Show `span_frames` frames across the window, around the frame now in the middle.
    pub fn zoom_to_span(&mut self, span_frames: f64, width_px: f32, total_frames: usize) {
        if !span_frames.is_finite() || span_frames <= 0.0 {
            return;
        }
        let middle = self.start + self.span_frames(width_px) * 0.5;
        self.set_range(middle - span_frames * 0.5, middle + span_frames * 0.5, width_px, total_frames);
    }
}
