//! Row and channel line data for the Files panel table, plus cell formatting.

use wavcraft_core::format_time;
use wavcraft_core::space::format_bytes;

use super::Col;

/// What a row shows about one open document.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The document's position in the order opened (what `SWITCH` takes).
    pub doc: usize,
    pub name: String,
    pub unsaved: bool,
    pub frames: u64,
    pub rate: u32,
    pub channels: usize,
    /// "16", "24", "32f" ... or "-" for a lossy file.
    pub bits: String,
    pub format: String,
    /// Empty for an untitled document.
    pub path: String,
    /// The BWF description or INFO title from the file's header; empty when it has none.
    pub title: String,
    /// The file's size on disk, 0 when unknown.
    pub size: u64,
    /// Added by File › Import: listed, but not open. `doc` then counts on past the open
    /// documents, and making the row current opens the file.
    pub imported: bool,
    /// The channels edits act on, as `ChannelMask` bits (all set when every channel is).
    pub mask: u64,
}

/// One line of the table: a file, or (under an expanded file) one of its channels.
#[derive(Debug, Clone, PartialEq)]
pub enum Line<'a> {
    File(&'a Row),
    /// Channel `ch` (0-based) of `row`.
    Channel {
        row: &'a Row,
        ch: usize,
    },
}

/// A channel's name: from the layout when it is a standard one (mono, stereo), else its
/// number (1..N). No channel-name metadata is read yet.
pub fn channel_label(channels: usize, ch: usize) -> String {
    match (channels, ch) {
        (1, _) => "Mono".to_string(),
        (2, 0) => "Left".to_string(),
        (2, _) => "Right".to_string(),
        _ => format!("Ch {}", ch + 1),
    }
}

impl Row {
    /// Whether channel `ch` is one edits act on.
    pub fn channel_active(&self, ch: usize) -> bool {
        ch < 64 && self.mask & (1 << ch) != 0
    }

    /// What expanded state is remembered by: the file's path, else its name (untitled documents).
    pub fn key(&self) -> String {
        if self.path.is_empty() { format!("untitled:{}", self.name) } else { self.path.clone() }
    }

    /// What the table shows in column `col`.
    pub fn cell(&self, col: Col) -> String {
        match col {
            Col::Name => self.name.clone(),
            Col::Unsaved => if self.unsaved { "*" } else { "" }.to_string(),
            Col::Duration => format_time(self.frames as usize, self.rate),
            Col::Rate => self.rate.to_string(),
            Col::Channels => self.channels.to_string(),
            Col::Bits => self.bits.clone(),
            Col::Format => self.format.clone(),
            Col::Path => self.path.clone(),
            Col::Title => self.title.clone(),
            Col::Size => {
                if self.size == 0 {
                    String::new()
                } else {
                    format_bytes(self.size)
                }
            }
        }
    }
}
