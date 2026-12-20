//! Save error, option, transform, chunk, and document-part types.

use std::fmt;
use std::io;
use std::ops::Range;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::dither::DitherSettings;
use crate::doc::DocState;
use crate::doc::edit::ChannelMask;

/// Why a save failed. The target is untouched in every case.
#[derive(Debug)]
pub enum SaveError {
    Io(io::Error),
    /// The document has no audio.
    Empty,
    /// The format cannot hold what was asked (FLAC and 32-bit samples).
    Unsupported(String),
    /// The save was cancelled: the temporary file is gone and the target is as it was (A263).
    Cancelled,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Io(e) => write!(f, "{e}"),
            SaveError::Empty => write!(f, "the file has no audio to save"),
            SaveError::Unsupported(why) => write!(f, "{why}"),
            SaveError::Cancelled => write!(f, "the save was cancelled"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<io::Error> for SaveError {
    fn from(e: io::Error) -> Self {
        SaveError::Io(e)
    }
}

/// A per-chunk change applied while a file is written (the batch runner's operations): the saved
/// file has `channels` channels, and `apply` fills `out` (that many buffers, each at least `n`
/// long) from the `n` frames of the document's channels in `input`. An error stops the save and
/// removes its temporary file (the batch runner's cancel).
pub type ApplyFn<'a> = &'a mut dyn FnMut(&[Vec<f32>], usize, &mut [Vec<f32>]) -> io::Result<()>;

/// The per-chunk change a [`crate::save::save_wav_transformed`] applies.
pub struct Transform<'a> {
    pub channels: usize,
    pub apply: ApplyFn<'a>,
}

/// A frame range and channel subset to write from a document.
#[derive(Debug, Clone)]
pub struct Part {
    pub frames: Range<u64>,
    pub channels: Vec<usize>,
}

impl Part {
    pub fn whole(doc: &DocState) -> Part {
        Part { frames: 0..doc.len_frames(), channels: (0..doc.channel_count()).collect() }
    }
    pub fn range(doc: &DocState, frames: Range<u64>, mask: ChannelMask) -> Part {
        let end = frames.end.min(doc.len_frames());
        Part { frames: frames.start.min(end)..end, channels: mask.active(doc.channel_count()) }
    }
}

/// An extra RIFF chunk written after the `data` chunk (markers, metadata). Other features
/// fill [`SaveOptions::extra_chunks`] with theirs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraChunk {
    pub id: [u8; 4],
    pub data: Vec<u8>,
}

/// What a WAV save writes besides the format and data chunks, and how it can be stopped (A262, A263).
#[derive(Debug)]
pub struct SaveOptions<'a> {
    /// "Include markers and other metadata" (A262): when false, the file holds only the format
    /// chunks (`fmt `, and `fact` where the sample type needs it) and `data`, and no chunk of
    /// the source file is copied.
    pub include_metadata: bool,
    /// The chunks that "metadata" means for this document, written after `data` only when
    /// `include_metadata` is set.
    pub extra_chunks: Vec<ExtraChunk>,
    /// Set from another thread to stop the save (A263): the temporary file is removed, the
    /// target untouched, and the save returns [`SaveError::Cancelled`].
    pub cancel: Option<&'a AtomicBool>,
    /// Test only: wait this long after each 64 K-frame block, so a cancel can be tested.
    pub block_delay: Duration,
    /// The Save As dither choice, resolved with [`crate::save::save_dither_for`] (A4.4); `None`: the document's own.
    pub dither: Option<DitherSettings>,
}

impl Default for SaveOptions<'_> {
    /// Metadata on, no extra chunks, no cancel, no delay: the same file [`crate::save::save_wav`] writes.
    fn default() -> Self {
        SaveOptions { include_metadata: true, extra_chunks: Vec::new(), cancel: None, block_delay: Duration::ZERO, dither: None }
    }
}

/// A part of a document to write as a WAV file: some channels (in this order), a frame range,
/// and the bytes of the `cue `/`LIST` chunks to put after the audio (empty for none).
/// Used by Extract Channels and by exporting ranges (f79). A slice never copies the source's
/// chunks or the document's markers, even when it covers the whole document.
pub struct Slice {
    pub channels: Vec<usize>,
    pub range: Range<u64>,
    pub markers: Vec<u8>,
}
