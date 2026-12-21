//! Zero-crossing selection nudging, channel mask toggling, and frame snapping on [`Editor`].

use std::ops::Range;

use crate::actions::catalog::ActionId;
use crate::actions::zero_crossing::{Toward, ZERO_CROSSING_REACH_MS, zero_crossing};
use crate::doc::edit::{ChannelMask, EditError};
use crate::snap;

use super::{Editor, Outcome};

impl Editor {
    /// The zero-crossing adjusts: each moved edge goes to the nearest sign change within
    /// [`ZERO_CROSSING_REACH_MS`] on its side; an edge with none there stays.
    pub(super) fn zero_crossings(&self, id: ActionId, sel: Range<u64>) -> Result<Outcome, EditError> {
        let doc = self.history.current();
        let reach = u64::from(doc.sample_rate()) * ZERO_CROSSING_REACH_MS / 1000;
        let channels = self.channels.within(doc.channel_count());
        let find = |frame: u64, toward: Toward| -> Result<u64, EditError> {
            Ok(zero_crossing(doc, channels, frame, toward, reach).map_err(EditError::from)?.unwrap_or(frame))
        };
        let (start, end) = match id {
            ActionId::ZeroInward => (find(sel.start, Toward::Right)?, find(sel.end, Toward::Left)?),
            ActionId::ZeroOutward => (find(sel.start, Toward::Left)?, find(sel.end, Toward::Right)?),
            ActionId::ZeroLeftToLeft => (find(sel.start, Toward::Left)?, sel.end),
            ActionId::ZeroLeftToRight => (find(sel.start, Toward::Right)?, sel.end),
            ActionId::ZeroRightToLeft => (sel.start, find(sel.end, Toward::Left)?),
            _ => (sel.start, find(sel.end, Toward::Right)?),
        };
        // An inward adjust never turns the selection inside out.
        let (selection, message) = if start < end {
            let moved = start != sel.start || end != sel.end;
            (
                start..end,
                Some(
                    if moved { "Selection edges moved to zero crossings" } else { "No other zero crossing within 10 ms; the edges stay" }.to_string(),
                ),
            )
        } else {
            (sel, Some("No zero crossings inside the selection within 10 ms".to_string()))
        };
        Ok(Outcome { doc_changed: false, selection, message })
    }

    /// Enable or disable channel `ch` for edits and the selection. At least one channel stays
    /// enabled; the mask is `ALL` again when every channel is.
    pub(super) fn toggle_channel(&mut self, ch: usize, selection: Range<u64>) -> Outcome {
        let count = self.channel_count();
        let cur = self.channels.within(count);
        let next = if cur.contains(ch) { cur.without(ch) } else { cur.with(ch) };
        let message = if next == ChannelMask::NONE {
            "At least one channel stays enabled".to_string()
        } else {
            self.channels = if next.covers_all(count) { ChannelMask::ALL } else { next };
            format!("Channel {} {}", ch + 1, if self.channels.within(count).contains(ch) { "enabled" } else { "disabled" })
        };
        Outcome { doc_changed: false, selection, message: Some(message) }
    }

    /// One flag per channel, `1` enabled and `0` not (`"10"`: only the first of two).
    pub fn enabled_flags(&self) -> String {
        let mask = self.channels.within(self.channel_count());
        (0..self.channel_count()).map(|c| if mask.contains(c) { '1' } else { '0' }).collect()
    }

    /// The snap step selection and cursor gestures call: `frame` moved to the nearest snap
    /// target within a few pixels (`frames_per_px` is the view's zoom), or unchanged when
    /// snapping is off. `targets` are the frames to snap to besides the ruler's ticks: the
    /// selection's edges and the cursor. Zero crossings use the enabled channels.
    pub fn snap(&self, frame: u64, frames_per_px: f64, targets: &[u64]) -> u64 {
        let doc = self.history.current();
        snap::snap_frame(doc, &self.snap, self.channels.within(doc.channel_count()), frames_per_px, targets, frame)
    }

    /// [`Editor::snap`] with the ruler's tick steps given as `Some((major, minor))` seconds, for a
    /// time display whose ticks are not decimal seconds (see [`snap::snap_frame_steps`]).
    pub fn snap_with(&self, frame: u64, frames_per_px: f64, targets: &[u64], steps: Option<(f64, f64)>) -> u64 {
        let doc = self.history.current();
        snap::snap_frame_steps(doc, &self.snap, self.channels.within(doc.channel_count()), frames_per_px, targets, frame, steps)
    }
}
