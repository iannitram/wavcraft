//! C082-a: the multitrack timeline view model (zoom, scroll, fit, row height), in seconds and
//! pixels. Every expected value is a power-of-two fraction worked out by hand, so the checks are
//! exact. Session end 64 s across 1024 px fits at 0.0625 s/px.

use wavcraft_core::multitrack::timeline::TimelineView;

#[path = "timeline_view/fit_and_bounds.rs"]
mod fit_and_bounds;
#[path = "timeline_view/scroll_and_clamp.rs"]
mod scroll_and_clamp;
#[path = "timeline_view/vertical_and_coords.rs"]
mod vertical_and_coords;
#[path = "timeline_view/zoom_horizontal.rs"]
mod zoom_horizontal;

/// Baseline session end in seconds for timeline view tests.
const END: f64 = 64.0;
/// Baseline viewport width in pixels for timeline view tests.
const W: f64 = 1024.0;

/// The fit view zoomed in 2x around the middle: start 16 s, 0.03125 s/px.
fn zoomed2() -> TimelineView {
    let mut v = TimelineView::fit(END, W);
    v.zoom_at(2.0, 512.0, W, END);
    v
}
