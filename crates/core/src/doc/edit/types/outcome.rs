use std::ops::Range;

use crate::doc::DocState;
use crate::markers::Shift;

use super::ChannelMask;

/// History labels.
pub const DELETE: &str = "Delete";
/// A Delete with only some channels active: a silence in those channels (Audition's label).
pub const DELETE_AUDIO: &str = "Delete Audio";
pub const CUT: &str = "Cut";
pub const PASTE: &str = "Paste";
/// The step Insert > Audio from File makes (Audition's wording was not seen; our choice).
pub const INSERT_FILE: &str = "Insert Audio from File";
/// Edit › Mix Paste (every mode).
pub const MIX_PASTE: &str = "Mix Paste";
pub const SILENCE: &str = "Silence";
pub const INSERT_SILENCE: &str = "Insert Silence";
pub const CROP: &str = "Crop";
/// Cut, Paste and Crop with only some channels active (Audition's labels).
pub const CUT_AUDIO: &str = "Cut Audio";
pub const PASTE_AUDIO: &str = "Paste Audio";
pub const CROP_AUDIO: &str = "Crop Audio";

/// What an edit changed, for the views (task 05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Nothing (an empty range, an empty clip).
    None,
    /// The length is the same; only `range` of `channels` changed.
    SameLength { range: Range<u64>, channels: ChannelMask },
    /// Everything from `frame` on may have moved.
    LengthFrom { frame: u64 },
}

/// The result of an edit.
#[derive(Debug, Clone)]
pub struct Edit {
    pub state: DocState,
    pub label: String,
    pub change: Change,
    /// The audio-position shifts the edit applied, in order (a compound edit stores each of its
    /// cuts). Empty for an edit that does not move time.
    pub shifts: Vec<Shift>,
}

impl Edit {
    /// Nothing changed: the state is the one the edit started from.
    pub fn is_noop(&self) -> bool {
        self.change == Change::None
    }

    pub(crate) fn noop(doc: &DocState, label: &str) -> Edit {
        Edit { state: doc.clone(), label: label.to_string(), change: Change::None, shifts: Vec::new() }
    }
}

/// Where a paste goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteAt {
    /// Insert at this frame; the rest moves later.
    Insert(u64),
    /// Replace this range.
    Replace(Range<u64>),
}
