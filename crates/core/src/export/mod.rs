//! Batch writes of parts of a document (f79): **Extract Channels to Mono Files** (A137) and
//! **Export Audio of Range Markers** (A185). Both go through [`crate::save::save_slice`], so the
//! samples are streamed out of the store 64 K frames at a time (never a whole channel in RAM),
//! each file is written to its own temporary name and renamed in only when complete, and a
//! failed write leaves no temporary file. The open document is never touched.
//!
//! **Careful with the owner's files:** these never replace a file that is already there. A name
//! in use gets `_2`, `_3`… (so running an export twice keeps both sets). File names are made
//! from marker names and patterns by [`sanitize_name`]: no path separators, no characters
//! Windows refuses, no reserved device names, never empty, so a marker called `../x` stays
//! inside the output folder.

mod channels;
mod naming;
mod ranges;

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::save::{SampleType, SaveError};

pub use self::channels::{DEFAULT_CHANNEL_PATTERN, extract_channels};
pub use self::naming::{channel_suffix, expand_pattern, sanitize_name};
pub use self::ranges::{DEFAULT_RANGE_PATTERN, export_ranges, exportable_ranges};

/// Why a batch write failed or was refused.
#[derive(Debug)]
pub enum ExportError {
    /// Nothing to write (one channel already, or no range markers); the message says what.
    Nothing(String),
    /// The output folder could not be made.
    Folder(io::Error),
    /// One file failed; the files named in `written` are complete, this one left nothing behind.
    Save { path: PathBuf, error: SaveError, written: Vec<PathBuf> },
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::Nothing(m) => write!(f, "{m}"),
            ExportError::Folder(e) => write!(f, "the output folder can't be used: {e}"),
            ExportError::Save { path, error, written } => {
                write!(f, "could not write {}: {error} ({} file(s) before it were written)", path.display(), written.len())
            }
        }
    }
}

impl std::error::Error for ExportError {}

/// Options for the batch writes.
#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub ty: SampleType,
    /// File name pattern without the extension: `{name}`, `{index}` (1-based, 3 digits),
    /// `{channel}` (extract only) and `{base}` (the document's name).
    pub pattern: String,
    /// Tests: each file fails once this many frames are out.
    #[doc(hidden)]
    pub fail_after: Option<u64>,
}

impl ExportOptions {
    pub fn new(ty: SampleType, pattern: &str) -> ExportOptions {
        ExportOptions { ty, pattern: pattern.to_string(), fail_after: None }
    }
}

pub(super) fn make_folder(folder: &Path) -> Result<(), ExportError> {
    std::fs::create_dir_all(folder).map_err(ExportError::Folder)
}
