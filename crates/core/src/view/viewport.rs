/// The closest zoom: one frame spread over this many pixels.
const MAX_PX_PER_FRAME: f64 = 16.0;

/// Which part of the file is on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// The frame at the left edge.
    pub start: f64,
    /// How many frames one pixel covers (below 1 when zoomed in past single samples).
    pub frames_per_px: f64,
}

impl Viewport {
    /// The whole file across `width_px` pixels.
    pub fn fit(total_frames: usize, width_px: f32) -> Viewport {
        Viewport { start: 0.0, frames_per_px: fit_scale(total_frames, width_px) }
    }

    /// The frame just past the right edge.
    pub fn end(&self, width_px: f32) -> f64 {
        self.start + self.frames_per_px * f64::from(width_px.max(0.0))
    }

    /// The frame under pixel `x` (0 = left edge).
    pub fn frame_at(&self, x: f32) -> f64 {
        self.start + self.frames_per_px * f64::from(x)
    }

    /// The pixel where `frame` is drawn (may be off screen).
    pub fn x_of(&self, frame: f64) -> f32 {
        ((frame - self.start) / self.frames_per_px) as f32
    }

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

    /// Keep the view inside the file and the zoom inside its limits.
    pub fn clamp(&mut self, width_px: f32, total_frames: usize) {
        let widest = fit_scale(total_frames, width_px);
        if !self.frames_per_px.is_finite() || self.frames_per_px <= 0.0 {
            self.frames_per_px = widest;
        }
        self.frames_per_px = self.frames_per_px.clamp((1.0 / MAX_PX_PER_FRAME).min(widest), widest);
        let last_start = (total_frames as f64 - self.frames_per_px * f64::from(width_px.max(1.0))).max(0.0);
        self.start = if self.start.is_finite() { self.start.clamp(0.0, last_start) } else { 0.0 };
    }
}

impl Viewport {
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

    /// The zoom navigator's handle: the visible range as `(left, right)` pixels of a bar
    /// `nav_px` wide that stands for the whole file.
    pub fn nav_handle(&self, view_px: f32, nav_px: f32, total_frames: usize) -> (f32, f32) {
        let total = total_frames.max(1) as f64;
        let to_x = |frame: f64| (frame / total * f64::from(nav_px)).clamp(0.0, f64::from(nav_px)) as f32;
        (to_x(self.start), to_x(self.end(view_px)))
    }

    /// Click outside the handle on the navigator: centre the view on pixel `x` of the bar.
    pub fn nav_jump(&mut self, x: f32, view_px: f32, nav_px: f32, total_frames: usize) {
        let frame = nav_frame(x, nav_px, total_frames);
        self.start = frame - self.frames_per_px * f64::from(view_px) * 0.5;
        self.clamp(view_px, total_frames);
    }

    /// Drag on the navigator with the pointer at pixel `x` of the bar. `grab` is how many frames
    /// the pointer was right of the view's start when the drag began (used by the body).
    pub fn nav_drag(&mut self, part: NavPart, x: f32, grab: f64, view_px: f32, nav_px: f32, total_frames: usize) {
        let frame = nav_frame(x, nav_px, total_frames);
        let end = self.end(view_px);
        let least = f64::from(view_px.max(1.0)) / MAX_PX_PER_FRAME;
        match part {
            NavPart::Body => {
                self.start = frame - grab;
                self.clamp(view_px, total_frames);
            }
            NavPart::Left => self.set_range(frame.min(end - least), end, view_px, total_frames),
            NavPart::Right => self.set_range(self.start, frame.max(self.start + least), view_px, total_frames),
        }
    }
}

/// How many Zoom to Time slots there are.
pub const ZOOM_SLOTS: usize = 5;
/// The shortest time a Zoom to Time slot can hold, in seconds.
const MIN_PRESET_SECS: f64 = 0.001;

/// The five Zoom to Time slots: each holds how many seconds the view should span.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomPresets(pub [f64; ZOOM_SLOTS]);

impl Default for ZoomPresets {
    fn default() -> ZoomPresets {
        ZoomPresets([0.1, 1.0, 5.0, 30.0, 120.0])
    }
}

impl ZoomPresets {
    /// Put `secs` in slot `slot` (0-based). Returns false, changing nothing, for a bad slot or time.
    pub fn set(&mut self, slot: usize, secs: f64) -> bool {
        if slot >= ZOOM_SLOTS || !secs.is_finite() || secs < MIN_PRESET_SECS {
            return false;
        }
        self.0[slot] = secs;
        true
    }

    /// The settings text: the five times in seconds, comma separated.
    pub fn to_text(&self) -> String {
        self.0.iter().map(|s| format!("{s}")).collect::<Vec<_>>().join(",")
    }

    /// Read [`to_text`](Self::to_text) back; a slot that is missing or unusable keeps its default.
    pub fn parse(text: &str) -> ZoomPresets {
        let mut out = ZoomPresets::default();
        for (slot, part) in text.split(',').take(ZOOM_SLOTS).enumerate() {
            if let Ok(secs) = part.trim().parse::<f64>() {
                out.set(slot, secs);
            }
        }
        out
    }
}

impl Viewport {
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

    /// How many frames the whole window shows.
    pub fn span_frames(&self, width_px: f32) -> f64 {
        self.frames_per_px * f64::from(width_px.max(1.0))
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

/// What a press on the zoom navigator grabbed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavPart {
    /// The middle of the handle: dragging scrolls.
    Body,
    /// The left edge: dragging zooms, the right end staying put.
    Left,
    /// The right edge.
    Right,
}

/// What is under pixel `x` of a navigator whose handle runs `handle.0..handle.1`: an edge when
/// within `edge_px` of it, the body between, `None` outside (a click there jumps).
///
/// Outside the handle an edge reaches 3 px at the default 6 px grab, so a click just beside a
/// small handle still jumps. Above 6 px the reach grows with the grab until it equals it at the
/// Large controls grab of 22 px (a 44 px touch target across the edge), and stays equal beyond.
pub fn nav_hit(handle: (f32, f32), x: f32, edge_px: f32) -> Option<NavPart> {
    let (l, r) = handle;
    // Narrow handles still get a body: the edges share the width.
    let edge = edge_px.min(((r - l) / 3.0).max(1.0));
    let reach = if edge_px > 6.0 { (3.0 + (edge_px - 6.0) * (19.0 / 16.0)).min(edge_px) } else { edge_px.min(3.0) };
    if x < l - reach || x > r + reach {
        None
    } else if x <= l + edge {
        Some(NavPart::Left)
    } else if x >= r - edge {
        Some(NavPart::Right)
    } else {
        Some(NavPart::Body)
    }
}

fn nav_frame(x: f32, nav_px: f32, total_frames: usize) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    (f64::from(x) / f64::from(nav_px.max(1.0))).clamp(0.0, 1.0) * total_frames as f64
}

fn fit_scale(total_frames: usize, width_px: f32) -> f64 {
    (total_frames.max(1) as f64 / f64::from(width_px.max(1.0))).max(1.0 / MAX_PX_PER_FRAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: usize = 48_000 * 3600;

    #[test]
    fn typed_view_values_move_and_zoom_the_view() {
        let mut v = Viewport::fit(HOUR, 1000.0);
        v.set_duration(48_000 * 60, 1000.0, HOUR);
        assert!((v.end(1000.0) - v.start - 48_000.0 * 60.0).abs() < 1.0);
        v.set_start(48_000 * 600, 1000.0, HOUR);
        assert_eq!(v.start, 48_000.0 * 600.0);
        v.set_end(48_000 * 1200, 1000.0, HOUR);
        assert!((v.end(1000.0) - 48_000.0 * 1200.0).abs() < 1.0);
        v.set_end(HOUR * 2, 1000.0, HOUR);
        assert!(v.end(1000.0) <= HOUR as f64 + 1.0, "kept inside the file");
    }

    #[test]
    fn fit_shows_the_whole_file() {
        let v = Viewport::fit(HOUR, 1200.0);
        assert_eq!(v.start, 0.0);
        assert!((v.end(1200.0) - HOUR as f64).abs() < 1e-3);
        assert!((v.frame_at(600.0) - HOUR as f64 / 2.0).abs() < 1e-3);
        assert!((v.x_of(HOUR as f64 / 4.0) - 300.0).abs() < 1e-3);
    }

    #[test]
    fn zoom_keeps_the_frame_under_the_cursor() {
        let mut v = Viewport::fit(HOUR, 1200.0);
        let under = v.frame_at(900.0);
        for _ in 0..10 {
            v.zoom_at(1.5, 900.0, 1200.0, HOUR);
            assert!((v.frame_at(900.0) - under).abs() < 1.0, "{} vs {under}", v.frame_at(900.0));
        }
        assert!(v.frames_per_px < Viewport::fit(HOUR, 1200.0).frames_per_px / 50.0);
        // All the way out again: back to the whole file, never past it.
        for _ in 0..40 {
            v.zoom_at(0.5, 900.0, 1200.0, HOUR);
        }
        assert_eq!(v, Viewport::fit(HOUR, 1200.0));
    }

    #[test]
    fn zoom_and_scroll_stop_at_the_limits() {
        let mut v = Viewport::fit(HOUR, 1200.0);
        for _ in 0..200 {
            v.zoom_at(2.0, 0.0, 1200.0, HOUR);
        }
        assert_eq!(v.frames_per_px, 1.0 / 16.0, "closest zoom is 16 px per frame");
        v.scroll_by(-1e9, 1200.0, HOUR);
        assert_eq!(v.start, 0.0);
        v.scroll_by(1e12, 1200.0, HOUR);
        assert!((v.end(1200.0) - HOUR as f64).abs() < 1e-6, "{}", v.end(1200.0));
        // Bad numbers leave a usable view behind.
        v.zoom_at(f64::NAN, 10.0, 1200.0, HOUR);
        v.zoom_at(0.0, 10.0, 1200.0, HOUR);
        v.scroll_by(f32::NAN, 1200.0, HOUR);
        let mut broken = Viewport { start: f64::NAN, frames_per_px: -3.0 };
        broken.clamp(1200.0, HOUR);
        assert_eq!(broken, Viewport::fit(HOUR, 1200.0));
        // A file shorter than the window still fits and cannot scroll.
        let mut tiny = Viewport::fit(10, 1200.0);
        tiny.scroll_by(500.0, 1200.0, 10);
        assert_eq!(tiny.start, 0.0);
    }

    #[test]
    fn reveal_scrolls_only_when_the_frame_is_off_screen() {
        let mut v = Viewport { start: 100_000.0, frames_per_px: 100.0 };
        let before = v;
        v.reveal(150_000.0, 1000.0, HOUR);
        assert_eq!(v, before, "already visible");
        v.reveal(50_000.0, 1000.0, HOUR);
        assert!(v.start < 50_000.0 && v.end(1000.0) > 50_000.0);
        v.reveal(900_000.0, 1000.0, HOUR);
        assert!(v.start < 900_000.0 && v.end(1000.0) > 900_000.0);
    }

    #[test]
    fn hand_drag_moves_the_picture_with_the_pointer() {
        let mut v = Viewport { start: 100_000.0, frames_per_px: 100.0 };
        v.drag_by(50.0, 1000.0, HOUR);
        assert_eq!(v.start, 95_000.0, "drag right: earlier audio");
        v.drag_by(-50.0, 1000.0, HOUR);
        assert_eq!(v.start, 100_000.0);
        v.drag_by(1e9, 1000.0, HOUR);
        assert_eq!(v.start, 0.0, "stops at the start");
        v.drag_by(-1e12, 1000.0, HOUR);
        assert!((v.end(1000.0) - HOUR as f64).abs() < 1e-6, "stops at the end");
    }

    #[test]
    fn zoom_click_keeps_the_clicked_frame_under_the_pointer() {
        let mut v = Viewport::fit(HOUR, 1200.0);
        let frame = 1_000_000.0;
        let x = v.x_of(frame);
        v.zoom_click(frame, false, 1200.0, HOUR);
        assert!((v.x_of(frame) - x).abs() < 1e-3);
        assert!((v.frames_per_px - Viewport::fit(HOUR, 1200.0).frames_per_px / 2.0).abs() < 1e-9);
        v.zoom_click(frame, true, 1200.0, HOUR);
        assert_eq!(v, Viewport::fit(HOUR, 1200.0), "out again is the whole file");
    }

    #[test]
    fn zoom_to_range_fills_the_view() {
        let mut v = Viewport::fit(HOUR, 1200.0);
        v.zoom_to_range(480_000.0, 240_000.0, 1200.0, HOUR);
        assert!((v.start - 240_000.0).abs() < 1e-6 && (v.end(1200.0) - 480_000.0).abs() < 1e-6);
        // Past the file's ends it is clipped to the file.
        v.zoom_to_range(-5_000.0, 96_000.0, 1200.0, HOUR);
        assert_eq!(v.start, 0.0);
        assert!((v.end(1200.0) - 96_000.0).abs() < 1e-6);
        // Empty or bad ranges change nothing.
        let before = v;
        v.zoom_to_range(500.0, 500.0, 1200.0, HOUR);
        v.zoom_to_range(f64::NAN, 10.0, 1200.0, HOUR);
        assert_eq!(v, before);
        // Tiny ranges stop at the closest zoom, centred on the range.
        v.zoom_to_range(100_000.0, 100_002.0, 1200.0, HOUR);
        assert_eq!(v.frames_per_px, 1.0 / 16.0);
        assert!((v.frame_at(600.0) - 100_001.0).abs() < 1e-6);
    }

    #[test]
    fn set_range_shows_exactly_the_range_asked_for() {
        let mut v = Viewport::fit(HOUR, 1200.0);
        v.set_range(1_000_000.0, 2_200_000.0, 1200.0, HOUR);
        assert_eq!(v.start, 1_000_000.0);
        assert!((v.end(1200.0) - 2_200_000.0).abs() < 1e-6);
        let before = v;
        v.set_range(5.0, 5.0, 1200.0, HOUR);
        v.set_range(f64::NAN, 9.0, 1200.0, HOUR);
        assert_eq!(v, before, "bad ranges change nothing");
        // Past the end or too tight: clamped like any other zoom.
        v.set_range(HOUR as f64 - 10.0, HOUR as f64 + 1e6, 1200.0, HOUR);
        assert!(v.end(1200.0) <= HOUR as f64 + 1e-6);
        v.set_range(100.0, 100.5, 1200.0, HOUR);
        assert_eq!(v.frames_per_px, 1.0 / 16.0);
    }

    #[test]
    fn the_navigator_handle_is_the_visible_part_of_the_bar() {
        let mut v = Viewport::fit(HOUR, 1000.0);
        assert_eq!(v.nav_handle(1000.0, 500.0, HOUR), (0.0, 500.0));
        v.set_range(HOUR as f64 / 4.0, HOUR as f64 / 2.0, 1000.0, HOUR);
        let (l, r) = v.nav_handle(1000.0, 400.0, HOUR);
        assert!((l - 100.0).abs() < 1e-3 && (r - 200.0).abs() < 1e-3, "{l} {r}");
    }

    #[test]
    fn navigator_clicks_and_drags_scroll_and_zoom() {
        let (view_px, nav_px) = (1000.0_f32, 400.0_f32);
        let mut v = Viewport::fit(HOUR, view_px);
        v.set_range(HOUR as f64 * 0.25, HOUR as f64 * 0.5, view_px, HOUR);
        let span = v.end(view_px) - v.start;
        // A click outside the handle centres the view there, same zoom.
        v.nav_jump(300.0, view_px, nav_px, HOUR);
        assert!((v.start + span / 2.0 - HOUR as f64 * 0.75).abs() < 1.0);
        assert!((v.end(view_px) - v.start - span).abs() < 1e-3);
        // Jumping to the far end stops at the end of the file.
        v.nav_jump(400.0, view_px, nav_px, HOUR);
        assert!((v.end(view_px) - HOUR as f64).abs() < 1e-3);
        // Dragging the body by 40 bar pixels moves the view by a tenth of the file.
        v.set_range(HOUR as f64 * 0.25, HOUR as f64 * 0.5, view_px, HOUR);
        let handle = v.nav_handle(view_px, nav_px, HOUR);
        let grab = (150.0 / f64::from(nav_px)) * HOUR as f64 - v.start;
        assert_eq!(nav_hit(handle, 150.0, 5.0), Some(NavPart::Body));
        v.nav_drag(NavPart::Body, 190.0, grab, view_px, nav_px, HOUR);
        assert!((v.start - HOUR as f64 * 0.35).abs() < 1.0, "{}", v.start);
        assert!((v.end(view_px) - v.start - span).abs() < 1e-3, "scrolling keeps the zoom");
        // The left edge zooms and the right end stays.
        let end = v.end(view_px);
        v.nav_drag(NavPart::Left, 100.0, 0.0, view_px, nav_px, HOUR);
        assert!((v.start - HOUR as f64 * 0.25).abs() < 1.0);
        assert!((v.end(view_px) - end).abs() < 1.0);
        // The right edge zooms and the left end stays; crossing over keeps a minimum width.
        let start = v.start;
        v.nav_drag(NavPart::Right, 399.0, 0.0, view_px, nav_px, HOUR);
        assert_eq!(v.start, start);
        assert!(v.end(view_px) > HOUR as f64 * 0.99);
        v.nav_drag(NavPart::Right, 0.0, 0.0, view_px, nav_px, HOUR);
        assert!(v.end(view_px) > v.start && v.frames_per_px >= 1.0 / 16.0);
        v.nav_drag(NavPart::Body, f32::NAN, 0.0, view_px, nav_px, HOUR);
        assert!(v.start.is_finite());
    }

    #[test]
    fn navigator_hit_testing_finds_edges_body_and_outside() {
        let handle = (100.0, 200.0);
        assert_eq!(nav_hit(handle, 101.0, 6.0), Some(NavPart::Left));
        assert_eq!(nav_hit(handle, 199.0, 6.0), Some(NavPart::Right));
        assert_eq!(nav_hit(handle, 150.0, 6.0), Some(NavPart::Body));
        assert_eq!(nav_hit(handle, 50.0, 6.0), None);
        assert_eq!(nav_hit(handle, 260.0, 6.0), None);
        // A sliver of a handle can still be grabbed and still has a middle.
        assert_eq!(nav_hit((100.0, 103.0), 101.5, 6.0), Some(NavPart::Body));
    }

    #[test]
    fn large_grab_widens_the_navigator_edges() {
        let handle = (100.0, 200.0);
        // Inside the handle: a 22 px grab takes 15 px in as the edge; the default 6 px does not.
        assert_eq!(nav_hit(handle, 115.0, 22.0), Some(NavPart::Left));
        assert_eq!(nav_hit(handle, 115.0, 6.0), Some(NavPart::Body));
        // Outside it: the reach grows with the grab, so 20 px out still takes the edge.
        assert_eq!(nav_hit(handle, 80.0, 22.0), Some(NavPart::Left));
        assert_eq!(nav_hit(handle, 80.0, 6.0), None);
        assert_eq!(nav_hit(handle, 220.0, 22.0), Some(NavPart::Right));
        // A 22 px grab is a 44 px target across the edge, no wider.
        assert_eq!(nav_hit(handle, 77.0, 22.0), None);
    }

    #[test]
    fn f69_zoom_around_a_frame_keeps_it_on_screen_and_off_screen_frames_come_to_the_middle() {
        let mut v = Viewport::fit(HOUR, 1200.0);
        v.set_range(1_000_000.0, 1_000_000.0 + 120_000.0, 1200.0, HOUR);
        let frame = v.frame_at(200.0);
        v.zoom_around_frame(2.0, frame, 1200.0, HOUR);
        assert!((v.x_of(frame) - 200.0).abs() < 0.01, "{}", v.x_of(frame));
        assert!((v.span_frames(1200.0) - 60_000.0).abs() < 1.0);
        // A frame far off screen is centred, then zoomed around.
        v.zoom_around_frame(2.0, 5_000_000.0, 1200.0, HOUR);
        assert!((v.x_of(5_000_000.0) - 600.0).abs() < 0.01);
        assert!((v.span_frames(1200.0) - 30_000.0).abs() < 1.0);
        // A factor of 1.5 changes the span by exactly that.
        let before = v.span_frames(1200.0);
        v.zoom_around_frame(1.5, 5_000_000.0, 1200.0, HOUR);
        assert!((before / v.span_frames(1200.0) - 1.5).abs() < 1e-9);
        // Bad numbers change nothing.
        let kept = v;
        v.zoom_around_frame(2.0, f64::NAN, 1200.0, HOUR);
        v.zoom_around_frame(f64::NAN, 100.0, 1200.0, HOUR);
        assert_eq!(v, kept);
        // Zooming right in near the start keeps the frame where it was and the view inside the file.
        let mut edge = Viewport::fit(HOUR, 1200.0);
        edge.zoom_around_frame(1e6, 10.0, 1200.0, HOUR);
        let x = Viewport::fit(HOUR, 1200.0).x_of(10.0);
        assert!((edge.x_of(10.0) - x).abs() < 0.01 && edge.start >= 0.0);
    }

    #[test]
    fn f69_zoom_to_span_keeps_the_middle_and_stays_inside_the_file() {
        let mut v = Viewport::fit(HOUR, 1200.0);
        v.set_range(2_000_000.0, 2_240_000.0, 1200.0, HOUR);
        v.zoom_to_span(48_000.0, 1200.0, HOUR);
        assert!((v.start - (2_120_000.0 - 24_000.0)).abs() < 1.0);
        assert!((v.span_frames(1200.0) - 48_000.0).abs() < 1.0);
        // Longer than the file: the whole file. Zero or NaN: nothing.
        v.zoom_to_span(1e12, 1200.0, HOUR);
        assert_eq!(v, Viewport::fit(HOUR, 1200.0));
        let kept = v;
        v.zoom_to_span(0.0, 1200.0, HOUR);
        v.zoom_to_span(f64::NAN, 1200.0, HOUR);
        assert_eq!(v, kept);
        // Next to the start the span is kept and the view slides right.
        v.zoom_to_span(96_000.0, 1200.0, HOUR);
        v.start = 0.0;
        v.zoom_to_span(48_000.0, 1200.0, HOUR);
        assert!(v.start >= 0.0 && (v.span_frames(1200.0) - 48_000.0).abs() < 1.0);
    }

    #[test]
    fn f69_presets_hold_five_times_round_trip_and_refuse_bad_ones() {
        let mut p = ZoomPresets::default();
        assert!(p.set(2, 7.5));
        assert!(!p.set(5, 1.0) && !p.set(0, f64::NAN) && !p.set(0, 0.0) && !p.set(0, -3.0));
        assert_eq!(p.0[2], 7.5);
        assert_eq!(ZoomPresets::parse(&p.to_text()), p);
        // Missing, junk and too-short values keep the default for that slot.
        let d = ZoomPresets::default();
        assert_eq!(ZoomPresets::parse("2, x, 0"), ZoomPresets([2.0, d.0[1], d.0[2], d.0[3], d.0[4]]));
        assert_eq!(ZoomPresets::parse(""), d);
    }
}
