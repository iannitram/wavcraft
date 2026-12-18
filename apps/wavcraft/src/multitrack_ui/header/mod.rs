//! Pinned track header controls (name, M/S/R/I, volume/pan, I/O & fx rows, resize handle) and Master row.

mod master;
mod mixer_row;
mod routing_fx;
mod track;

use egui::Rect;
use wavcraft_core::multitrack::soundcraft_model::{BusId, Route, TrackId};

/// Per-track metadata snapshot extracted before drawing the track header.
pub(super) struct TrackHeaderInfo {
    pub(super) id: TrackId,
    pub(super) is_bus: bool,
    pub(super) cur_out: Route,
    pub(super) cur_in_bus: Option<BusId>,
    pub(super) name: String,
    pub(super) chans: usize,
    pub(super) fmt_label: &'static str,
    pub(super) clip_count: usize,
    pub(super) orig_mute: bool,
    pub(super) orig_solo: bool,
    pub(super) orig_vol: f32,
    pub(super) orig_mon: bool,
    pub(super) orig_pan: f32,
    pub(super) orig_arm: bool,
    pub(super) row_h: f32,
    pub(super) header: Rect,
}

/// Mutable per-frame control edits accumulated across track header rows before committing.
struct TrackHeaderEdits {
    mute: bool,
    solo: bool,
    vol: f32,
    mon: bool,
    pan: f32,
    pan_changed: bool,
    arm: bool,
}
