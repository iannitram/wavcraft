//! Table column definitions, sorting comparators, parsing, and persisted column preferences.

use std::cmp::Ordering;

use wavcraft_core::i18n::tr;
use wavcraft_core::recent;

use super::Row;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Col {
    Name,
    Unsaved,
    Duration,
    Rate,
    Channels,
    Bits,
    Format,
    Path,
    Title,
    Size,
}

impl Col {
    pub const ALL: [Col; 10] =
        [Col::Name, Col::Unsaved, Col::Duration, Col::Rate, Col::Channels, Col::Bits, Col::Format, Col::Path, Col::Title, Col::Size];
    /// The columns shown until a choice is made: the metadata ones (`Title`, `Size`) are opt-in.
    pub const DEFAULT: [Col; 8] = [Col::Name, Col::Unsaved, Col::Duration, Col::Rate, Col::Channels, Col::Bits, Col::Format, Col::Path];

    /// The column's name in the control channel.
    pub fn key(self) -> &'static str {
        match self {
            Col::Name => "name",
            Col::Unsaved => "unsaved",
            Col::Duration => "duration",
            Col::Rate => "rate",
            Col::Channels => "channels",
            Col::Bits => "bits",
            Col::Format => "format",
            Col::Path => "path",
            Col::Title => "title",
            Col::Size => "size",
        }
    }

    /// The header text.
    pub fn title(self) -> &'static str {
        match self {
            Col::Name => "Name",
            Col::Unsaved => "*",
            Col::Duration => "Duration",
            Col::Rate => "Rate",
            Col::Channels => "Ch",
            Col::Bits => "Bits",
            Col::Format => "Format",
            Col::Path => "Path",
            Col::Title => "Title",
            Col::Size => "Size",
        }
    }

    /// The column's name in the Columns menu: in full where the header is short.
    pub fn menu_title(self) -> String {
        match self {
            Col::Unsaved => tr("menu.column.unsaved"),
            Col::Channels => tr("menu.column.channels"),
            _ => self.title().to_string(),
        }
    }

    pub fn parse(s: &str) -> Option<Col> {
        Col::ALL.into_iter().find(|c| c.key().eq_ignore_ascii_case(s.trim()))
    }

    pub(super) fn compare(self, a: &Row, b: &Row) -> Ordering {
        match self {
            Col::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            Col::Unsaved => a.unsaved.cmp(&b.unsaved),
            // Lengths compare as time, not as frames: a 48 kHz and a 44.1 kHz file differ.
            Col::Duration => (u128::from(a.frames) * u128::from(b.rate.max(1))).cmp(&(u128::from(b.frames) * u128::from(a.rate.max(1)))),
            Col::Rate => a.rate.cmp(&b.rate),
            Col::Channels => a.channels.cmp(&b.channels),
            Col::Bits => a.bits.len().cmp(&b.bits.len()).then_with(|| a.bits.cmp(&b.bits)),
            Col::Format => a.format.cmp(&b.format),
            Col::Path => a.path.to_lowercase().cmp(&b.path.to_lowercase()),
            Col::Title => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
            Col::Size => a.size.cmp(&b.size),
        }
    }
}

/// The columns named in `text` (commas or spaces between), in that order. `default` and `all`
/// stand for those sets. An unknown name, or none at all, is an error.
pub fn parse_columns(text: &str) -> Result<Vec<Col>, String> {
    let mut out: Vec<Col> = Vec::new();
    for word in text.split(|c: char| c == ',' || c.is_whitespace()).filter(|w| !w.is_empty()) {
        let more: Vec<Col> = match word.to_ascii_lowercase().as_str() {
            "default" => Col::DEFAULT.to_vec(),
            "all" => Col::ALL.to_vec(),
            _ => vec![
                Col::parse(word).ok_or_else(|| format!("no column {word:?}: {}", Col::ALL.iter().map(|c| c.key()).collect::<Vec<_>>().join(", ")))?,
            ],
        };
        for c in more {
            if !out.contains(&c) {
                out.push(c);
            }
        }
    }
    if out.is_empty() { Err("name at least one column".to_string()) } else { Ok(out) }
}

/// `name,duration,…` for the control channel and the saved choice.
pub fn columns_text(cols: &[Col]) -> String {
    cols.iter().map(|c| c.key()).collect::<Vec<_>>().join(",")
}

const COLUMNS_FILE: &str = "files-columns.txt";

/// The columns chosen last time, when a choice was saved.
pub fn load_columns() -> Option<Vec<Col>> {
    let text = std::fs::read_to_string(recent::config_file(COLUMNS_FILE)?).ok()?;
    let line = text.lines().find(|l| !l.trim().is_empty() && !l.starts_with('#'))?;
    parse_columns(line).ok()
}

/// Keep the choice for the next run.
pub fn save_columns(cols: &[Col]) -> Result<(), String> {
    let path = recent::config_file(COLUMNS_FILE).ok_or("this system has no settings folder")?;
    recent::write_atomic(&path, &format!("# WavCraft: the Files panel's columns, in order.\n{}\n", columns_text(cols))).map_err(|e| e.to_string())
}
