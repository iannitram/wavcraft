//! Recording into an open document (roadmap C026 record at the cursor or over the selection,
//! C027 punch-in, C030 record target channel).
//!
//! The take is recorded to its own file first (`record`), crash-safe and never touched by this
//! module. When it is done and has been opened through the normal streamed open, [`apply_take`]
//! turns it into one [`Edit`] on the document: pure, like every edit in [`edit`], so it is one
//! history step and the document is unchanged if it fails.

mod apply;

use std::ops::Range;

use super::DocState;
use super::edit::ChannelMask;

pub use apply::{MAX_OFFSET_MS, apply_take, apply_take_with_offset, offset_frames, resolve_offset_ms};

/// History labels.
pub const RECORD: &str = "Record";
pub const RECORD_OVER: &str = "Record Over";
pub const PUNCH_IN: &str = "Punch In";

/// Where the take goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecMode {
    /// Put the take in at the cursor; what follows moves along (the file grows).
    Insert,
    /// Put the take in place of the selection. With only a cursor, it overwrites from the
    /// cursor for the take's length (the file never grows).
    Replace,
    /// Play from a preroll, record only inside the selection and replace that range (same
    /// length). The take stops by itself at the selection's end.
    Punch,
}

impl RecMode {
    /// Parse a record mode name (`"insert"`, `"replace"`, or `"punch"`).
    pub fn parse(text: &str) -> Option<RecMode> {
        match text {
            "insert" => Some(RecMode::Insert),
            "replace" => Some(RecMode::Replace),
            "punch" => Some(RecMode::Punch),
            _ => None,
        }
    }

    /// Return the canonical name of this record mode.
    pub fn name(self) -> &'static str {
        match self {
            RecMode::Insert => "insert",
            RecMode::Replace => "replace",
            RecMode::Punch => "punch",
        }
    }
}

/// Which channels of the document the take goes into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecTarget {
    #[default]
    Both,
    Left,
    Right,
}

impl RecTarget {
    /// Parse a record target channel name (`"both"`, `"L"`, `"R"`, etc.).
    pub fn parse(text: &str) -> Option<RecTarget> {
        match text {
            "both" | "B" | "b" => Some(RecTarget::Both),
            "L" | "l" | "left" => Some(RecTarget::Left),
            "R" | "r" | "right" => Some(RecTarget::Right),
            _ => None,
        }
    }

    /// Return the canonical name of this record target.
    pub fn name(self) -> &'static str {
        match self {
            RecTarget::Both => "both",
            RecTarget::Left => "L",
            RecTarget::Right => "R",
        }
    }
}

/// What a recording into the document was asked to do, fixed when it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecPlan {
    pub mode: RecMode,
    pub target: RecTarget,
    /// The cursor (frames) when the recording started.
    pub cursor: u64,
    /// The selection (frames) when it started; empty is just the cursor.
    pub selection: Range<u64>,
}

impl RecPlan {
    /// Whether this plan can be carried out on `doc`. Called before anything is recorded, so a
    /// plan that cannot work never gets as far as a take.
    pub fn check(&self, doc: &DocState) -> Result<(), String> {
        let n = doc.channel_count();
        match self.target {
            RecTarget::Right if n < 2 => return Err("the file has no right channel".to_string()),
            RecTarget::Both if n > 2 => return Err("recording into both channels needs a mono or stereo file; choose left or right".to_string()),
            _ => {}
        }
        if self.mode == RecMode::Punch && self.selection.start >= self.selection.end {
            return Err("punch-in records inside a selection: select the range to replace first".to_string());
        }
        if self.mode == RecMode::Insert && !self.mask(n).covers_all(n) {
            return Err("insert records into both channels (one channel cannot grow alone): use replace or punch-in for one channel".to_string());
        }
        Ok(())
    }

    /// How many channels the take is recorded with: both channels of a stereo file, else one.
    pub fn take_channels(&self, doc: &DocState) -> u16 {
        if self.target == RecTarget::Both { doc.channel_count().clamp(1, 2) as u16 } else { 1 }
    }

    /// The most frames the take may hold: a punch stops at the selection's end.
    pub fn limit_frames(&self) -> Option<u64> {
        self.limit_frames_with_offset(0)
    }

    /// [`limit_frames`](Self::limit_frames) for a recording that will have `offset_frames`
    /// dropped from the front of the take (C010): the take runs that much longer, so the
    /// range still gets filled to its end.
    pub fn limit_frames_with_offset(&self, offset_frames: u64) -> Option<u64> {
        (self.mode == RecMode::Punch).then(|| self.selection.end.saturating_sub(self.selection.start).saturating_add(offset_frames))
    }

    /// Channel mask for this target clamped to a document with `n` channels.
    fn mask(&self, n: usize) -> ChannelMask {
        match self.target {
            RecTarget::Both => ChannelMask::ALL,
            RecTarget::Left => ChannelMask::only(0),
            RecTarget::Right => ChannelMask::only(1),
        }
        .within(n)
    }
}
