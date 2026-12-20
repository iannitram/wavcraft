use std::ops::Range;

use crate::doc::edit::{ChannelMask, Clip, Crossfades, EditError};
use crate::doc::history::History;
use crate::effects::EffectParams;
use crate::snap::{self, SnapSettings};

use super::catalog::ActionId;
use super::zero_crossing::{Toward, ZERO_CROSSING_REACH_MS, zero_crossing};

mod dispatch;
mod menu;

/// What a run did, for the window to follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The document changed: views and the player must read the new state.
    pub doc_changed: bool,
    /// The selection after the action (`start == end` is just the cursor).
    pub selection: Range<u64>,
    /// A message for the status bar.
    pub message: Option<String>,
}

/// What [`Editor::delete_silence`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilenceDone {
    pub outcome: Outcome,
    /// Stretches shortened.
    pub stretches: usize,
    /// Frames removed in all.
    pub removed_frames: u64,
}

/// One open document's editing state: its history, the active channels and the clipboard.
pub struct Editor {
    pub history: History,
    /// The channels edits act on (Up / Down pick one, as in Audition).
    pub channels: ChannelMask,
    /// The five internal clipboards (Set Current Clipboard); each holds a clip until replaced.
    pub clipboards: [Option<Clip>; CLIPBOARDS],
    /// Which clipboard Cut, Copy and Paste use (0 to 4; the menu says 1 to 5).
    pub current_clipboard: usize,
    pub crossfades: Crossfades,
    /// What Repeat Last Command runs again (None until a repeatable command has run).
    pub last: Option<Repeat>,
    /// The numbers Amplify and Normalize use.
    pub params: EffectParams,
    /// Snapping (f09, f49): the master switch and what it pulls to.
    pub snap: SnapSettings,
}

/// How many internal clipboards there are.
pub const CLIPBOARDS: usize = 5;

/// A command Repeat Last Command can run again, with its settings.
#[derive(Debug, Clone, PartialEq)]
pub enum Repeat {
    /// An action from the table, on the selection at the time of the repeat.
    Action(ActionId),
    /// Insert › Silence of this many frames, at the cursor.
    InsertSilence(u64),
    /// A registered effect (its index in [`crate::effects::all`]) with the settings it last ran with.
    Effect(u16, Vec<f64>),
    /// DeClipper with `[threshold_db, min_run]`.
    DeClip(Vec<f64>),
    /// DeClicker with `[sensitivity, max_width_ms]`.
    DeClick(Vec<f64>),
    /// Automatic Click Remover with `[threshold, complexity]`.
    AutoClick(Vec<f64>),
}

/// What [`ActionId::RepeatLastDialog`] (`F2` / `Ctrl+R`) opens or runs for the remembered command.
#[derive(Debug, Clone, PartialEq)]
pub enum RepeatDialog {
    /// No repeatable command has run yet, or it cannot run with the current selection.
    Unavailable,
    /// Reopen the effect dialog for effect `index` in [`crate::effects::all`] pre-filled with these settings.
    Effect(u16, Vec<f64>),
    /// Reopen the Insert › Silence dialog pre-filled with this many frames.
    InsertSilence(u64),
    /// The last command has no dialog (a parameterless effect or a repeatable edit action): run [`ActionId::RepeatLast`] directly.
    RunNow,
}

impl Editor {
    pub fn new(history: History) -> Editor {
        Editor {
            history,
            channels: ChannelMask::ALL,
            clipboards: Default::default(),
            current_clipboard: 0,
            crossfades: Crossfades::default(),
            last: None,
            params: EffectParams::default(),
            snap: SnapSettings::default(),
        }
    }

    pub(super) fn len(&self) -> u64 {
        self.history.current().len_frames()
    }

    pub(super) fn channel_count(&self) -> usize {
        self.history.current().channel_count()
    }

    /// The zero-crossing adjusts: each moved edge goes to the nearest sign change within
    /// [`ZERO_CROSSING_REACH_MS`] on its side; an edge with none there stays.
    fn zero_crossings(&self, id: ActionId, sel: Range<u64>) -> Result<Outcome, EditError> {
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
    fn toggle_channel(&mut self, ch: usize, selection: Range<u64>) -> Outcome {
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
