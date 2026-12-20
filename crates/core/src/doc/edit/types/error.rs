use std::fmt;
use std::io;
use std::ops::Range;

use crate::doc::DocError;

/// Why an edit could not be made. The document is unchanged.
#[derive(Debug)]
pub enum EditError {
    /// The range runs past the end (or starts after it ends).
    OutOfRange {
        range: Range<u64>,
        len: u64,
    },
    /// A clip at another sample rate (Audition converts; WavCraft refuses for now).
    SampleRate {
        clip: u32,
        doc: u32,
    },
    /// A clip whose channels don't map onto the document's (equal counts, mono into any, or any
    /// into mono are the cases that do).
    Channels {
        clip: usize,
        doc: usize,
    },
    /// The cancel flag was set. Blocks already written die with the pieces that held them.
    Cancelled,
    /// A conversion that can't be made (a setting out of range, a channel layout with no mapping).
    Unsupported(String),
    Io(io::Error),
    Doc(DocError),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::OutOfRange { range, len } => write!(f, "frames {}..{} are outside a document of {len} frames", range.start, range.end),
            EditError::SampleRate { clip, doc } => {
                write!(f, "the clipboard is at {clip} Hz and the document at {doc} Hz; converting sample rates is not supported yet")
            }
            EditError::Channels { clip, doc } => write!(f, "a {clip}-channel clip can't be pasted into a {doc}-channel document"),
            EditError::Cancelled => write!(f, "cancelled"),
            EditError::Unsupported(why) => write!(f, "{why}"),
            EditError::Io(e) => write!(f, "{e}"),
            EditError::Doc(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for EditError {}

impl From<io::Error> for EditError {
    fn from(e: io::Error) -> Self {
        EditError::Io(e)
    }
}

impl From<DocError> for EditError {
    fn from(e: DocError) -> Self {
        EditError::Doc(e)
    }
}
