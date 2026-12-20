//! Individual status bar field definitions, settings keys, and menu labels.

/// One item the status bar can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusField {
    /// The file's name.
    Name,
    /// The file format (WAV, FLAC…).
    Format,
    SampleRate,
    /// The sample type: 16-bit, 24-bit, float…
    BitDepth,
    Channels,
    /// The size the audio takes uncompressed.
    FileSize,
    Duration,
    /// Free space in the session folder's disk.
    FreeSpace,
    /// The cursor, or the selection's start and end.
    Selection,
    /// The selection's length (when there is one).
    SelectionLength,
    /// The output device.
    Output,
}

impl StatusField {
    pub const ALL: [StatusField; 11] = [
        StatusField::Name,
        StatusField::Format,
        StatusField::SampleRate,
        StatusField::BitDepth,
        StatusField::Channels,
        StatusField::FileSize,
        StatusField::Duration,
        StatusField::FreeSpace,
        StatusField::Selection,
        StatusField::SelectionLength,
        StatusField::Output,
    ];

    /// The name used in the settings file and by the control channel.
    pub fn key(self) -> &'static str {
        match self {
            StatusField::Name => "name",
            StatusField::Format => "format",
            StatusField::SampleRate => "sample_rate",
            StatusField::BitDepth => "bit_depth",
            StatusField::Channels => "channels",
            StatusField::FileSize => "file_size",
            StatusField::Duration => "duration",
            StatusField::FreeSpace => "free_space",
            StatusField::Selection => "selection",
            StatusField::SelectionLength => "selection_length",
            StatusField::Output => "output",
        }
    }

    /// The name in the right-click menu.
    pub fn label(self) -> &'static str {
        match self {
            StatusField::Name => "File name",
            StatusField::Format => "File format",
            StatusField::SampleRate => "Sample rate",
            StatusField::BitDepth => "Bit depth",
            StatusField::Channels => "Channels",
            StatusField::FileSize => "File size (uncompressed)",
            StatusField::Duration => "Duration",
            StatusField::FreeSpace => "Free space",
            StatusField::Selection => "Cursor / selection",
            StatusField::SelectionLength => "Selection length",
            StatusField::Output => "Output device",
        }
    }

    /// The field called `key` (its settings name, ignoring case; `-` and spaces count as `_`).
    pub fn parse(key: &str) -> Option<StatusField> {
        let key = key.trim().to_ascii_lowercase().replace(['-', ' '], "_");
        StatusField::ALL.into_iter().find(|f| f.key() == key)
    }

    /// Shown in a new install: what the bar always showed, except size and free space.
    pub fn shown_by_default(self) -> bool {
        !matches!(self, StatusField::FileSize | StatusField::FreeSpace)
    }

    /// Bitmask position for `self` within [`StatusField::ALL`]; defaults to bit 0 if unmapped.
    pub(super) fn bit(self) -> u16 {
        1 << StatusField::ALL.iter().position(|f| *f == self).unwrap_or(0)
    }
}
