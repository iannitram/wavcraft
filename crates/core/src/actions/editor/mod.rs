//! Single-document waveform editor state, action outcomes, and repeat-last command descriptors.

use std::ops::Range;

use crate::doc::edit::{ChannelMask, Clip, Crossfades};
use crate::doc::history::History;
use crate::effects::EffectParams;
use crate::snap::SnapSettings;

use super::catalog::ActionId;

mod dispatch;
mod menu;
mod ops;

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
    /// Creates an editor around `history` with all channels enabled, default crossfades, and default snap settings.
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

    /// Returns the frame length of the current document state.
    pub(super) fn len(&self) -> u64 {
        self.history.current().len_frames()
    }

    /// Returns the channel count of the current document state.
    pub(super) fn channel_count(&self) -> usize {
        self.history.current().channel_count()
    }
}
