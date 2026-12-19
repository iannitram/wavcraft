//! Layout constants, theme-backed metric helpers, and per-frame coordinate/action state.

use wavcraft_core::multitrack::MtError;
use wavcraft_core::multitrack::soundcraft_model::{BusId, ClipId, TrackId};

use crate::theme;

use super::super::menu;

/// The track-header column's width (`theme::metrics().multitrack_header_width`).
pub(in crate::multitrack_ui) fn header_w() -> f32 {
    theme::metrics().multitrack_header_width
}

/// A track's height before it is resized (`theme::metrics().multitrack_row_height`).
pub(in crate::multitrack_ui) fn row_h() -> f32 {
    theme::metrics().multitrack_row_height
}

/// The shortest a track gets: one row of header (name, M, S, R, I), as Audition's smallest.
pub(in crate::multitrack_ui) const MIN_ROW_H: f32 = 40.0;
pub(in crate::multitrack_ui) const MAX_ROW_H: f32 = 480.0;
/// The height of one row of track-header controls, spacing included.
pub(in crate::multitrack_ui) const HEADER_ROW_H: f32 = 22.0;

/// The time ruler's height (`theme::metrics().multitrack_ruler_height`).
pub(in crate::multitrack_ui) fn ruler_h() -> f32 {
    theme::metrics().multitrack_ruler_height
}

pub(in crate::multitrack_ui) const HSCROLL_H: f32 = 12.0;
pub(in crate::multitrack_ui) const SNAP_PX: f32 = 8.0;
pub(in crate::multitrack_ui) const PEAK_BINS_PER_SEC: f32 = 250.0;

/// The sample rates the New Multitrack Session dialog lists, as Audition's does.
pub(in crate::multitrack_ui) const DIALOG_RATES: [u32; 13] =
    [192_000, 176_400, 96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 22_050, 16_000, 11_025, 8_000, 6_000];

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::multitrack_ui) enum HeaderTab {
    #[default]
    Fx,
    Io,
}

/// Per-frame timeline layout and playback coordinates shared across ruler, header, lane, and clip helpers.
#[derive(Clone, Copy)]
pub(in crate::multitrack_ui) struct FrameMetrics {
    pub(in crate::multitrack_ui) avail_w: f32,
    pub(in crate::multitrack_ui) avail_lane_w: f32,
    pub(in crate::multitrack_ui) content_w: f32,
    pub(in crate::multitrack_ui) max_scroll_x: f32,
    pub(in crate::multitrack_ui) rate_hz: f64,
    pub(in crate::multitrack_ui) pps: f32,
    pub(in crate::multitrack_ui) scroll_x: f32,
    pub(in crate::multitrack_ui) ph_samples: i64,
    pub(in crate::multitrack_ui) snap_enabled: bool,
}

/// Deferred mutations collected while drawing tracks and clips, applied once the track loop finishes.
#[derive(Default)]
pub(in crate::multitrack_ui) struct FrameActions {
    pub(in crate::multitrack_ui) remove: Option<TrackId>,
    pub(in crate::multitrack_ui) drag_begin: Option<(ClipId, TrackId, egui::Pos2, bool)>,
    pub(in crate::multitrack_ui) slip_begin: Option<(ClipId, f32)>,
    pub(in crate::multitrack_ui) razor_split: Option<(TrackId, ClipId, i64, bool)>,
    pub(in crate::multitrack_ui) trim_ended: bool,
    pub(in crate::multitrack_ui) vol_drag_ended: bool,
    pub(in crate::multitrack_ui) route_track: Option<(TrackId, Option<BusId>)>,
    pub(in crate::multitrack_ui) trim_clip_to: Option<(TrackId, ClipId, bool, i64)>,
    pub(in crate::multitrack_ui) focus_fx_track: Option<TrackId>,
    pub(in crate::multitrack_ui) failure: Option<String>,
    pub(in crate::multitrack_ui) pending: Option<menu::MtCmd>,
}

pub(in crate::multitrack_ui) fn note(failure: &mut Option<String>, r: Result<(), MtError>) {
    if let Err(e) = r {
        *failure = Some(e.to_string());
    }
}
