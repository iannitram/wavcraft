use super::{MAX_PX_PER_FRAME, Viewport};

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

impl Viewport {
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
