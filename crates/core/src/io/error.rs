//! Error types and header validation helpers for streamed audio opening.

use std::io;
use std::path::PathBuf;

use crate::settings::HOW_TO_CHANGE;
use crate::space::format_bytes;

/// Why a file could not be opened.
#[derive(Debug, Clone, PartialEq)]
pub enum OpenError {
    /// Reading the file (or writing the session store) failed.
    Io(String),
    /// The bytes are not audio we can decode.
    Decode(String),
    /// The file decoded to no audio at all.
    Empty,
    /// The cancel flag was set. The session folder is gone.
    Cancelled,
    /// Checked before writing: the disk holding the session folder `folder` has `free` bytes,
    /// and the store needs about `needed` (`estimated`: guessed from a compressed file's size).
    /// Nothing was written.
    NoSpace { needed: u64, free: u64, folder: PathBuf, estimated: bool },
    /// The disk holding the session folder `folder` filled up while the store was written. The
    /// partial session is gone.
    DiskFull { folder: PathBuf },
    /// The session folder `folder` (the one session folders are made in) could not be made or
    /// written to (`reason`, the system's words). Nothing was read past the file's start.
    SessionFolder { folder: PathBuf, reason: String },
    /// An append (f57): the file's sample rate is not the one the document has. Nothing was written.
    RateMismatch { file: u32, expected: u32 },
}

impl std::fmt::Display for OpenError {
    /// Format a user-facing description of why the audio file could not be opened.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Io(e) => write!(f, "cannot read the file: {e}"),
            OpenError::Decode(e) => write!(f, "cannot decode the file: {e}"),
            OpenError::Empty => write!(f, "the file holds no audio"),
            OpenError::Cancelled => write!(f, "opening was cancelled"),
            OpenError::NoSpace { needed, free, folder, estimated } => write!(
                f,
                "not enough disk space to open it: it needs about {}{} in the session folder {}, and that disk has {} free. \
                 Free some space there, or choose another session folder ({}).",
                format_bytes(*needed),
                if *estimated { " (estimated from the file's size)" } else { "" },
                folder.display(),
                format_bytes(*free),
                HOW_TO_CHANGE
            ),
            OpenError::DiskFull { folder } => write!(
                f,
                "the disk holding the session folder {} filled up while opening it; nothing was kept. \
                 Free some space there, or choose another session folder ({}).",
                folder.display(),
                HOW_TO_CHANGE
            ),
            OpenError::SessionFolder { folder, reason } => write!(
                f,
                "the session folder {} can't be written to ({reason}), so the file was not opened. \
                 Choose another session folder ({}).",
                folder.display(),
                HOW_TO_CHANGE
            ),
            OpenError::RateMismatch { file, expected } => {
                write!(f, "its sample rate is {file} Hz and the document's is {expected} Hz; convert one of them first")
            }
        }
    }
}

impl std::error::Error for OpenError {}

impl From<io::Error> for OpenError {
    /// Wrap a raw filesystem I/O error as `OpenError::Io`.
    fn from(e: io::Error) -> Self {
        OpenError::Io(e.to_string())
    }
}

/// Build an `OpenError::Decode` for structurally invalid or corrupted audio data.
pub(crate) fn malformed(what: impl std::fmt::Display) -> OpenError {
    OpenError::Decode(format!("malformed audio: {what}"))
}

/// Build an `OpenError::Decode` for a valid audio format or feature WavCraft does not support.
pub(crate) fn unsupported(what: impl std::fmt::Display) -> OpenError {
    OpenError::Decode(format!("unsupported audio: {what}"))
}

/// Refuses a file of `format` with more channels than WavCraft opens. Called as soon as the
/// header gives the count, before any buffer is reserved for the channels.
pub(super) fn check_channel_count(format: &str, channels: usize) -> Result<(), OpenError> {
    if channels > crate::channels::MAX_CHANNELS {
        return Err(unsupported(format!("{format} with {channels} channels (at most {} are supported)", crate::channels::MAX_CHANNELS)));
    }
    Ok(())
}

/// The highest sample rate a file may declare (Hz). 768 kHz is the top of what converters and
/// DXD work use; a header above it is damaged or hostile, and is refused before anything is
/// written (the README's rule: numbers from a file are checked before use).
pub const MAX_SAMPLE_RATE_HZ: u32 = 768_000;

/// Refuse a sample rate of 0 or above [`MAX_SAMPLE_RATE_HZ`]; `what` names the file's kind.
pub(crate) fn check_rate(rate: u32, what: &str) -> Result<(), OpenError> {
    if rate == 0 {
        return Err(malformed(format!("{what} declares a zero sample rate")));
    }
    if rate > MAX_SAMPLE_RATE_HZ {
        return Err(malformed(format!("{what} declares a sample rate of {rate} Hz; WavCraft opens up to {MAX_SAMPLE_RATE_HZ} Hz")));
    }
    Ok(())
}

/// The warning for a sample size under 8 bits (`bits`), which is read as whole bytes: the WAV and
/// AIFF formats store every sample left-justified in whole bytes, so the low bits are padding.
/// Sizes of 9 bits or more that aren't whole bytes (12- or 20-bit recorders) are stored the same
/// way and are not warned about.
pub(super) fn small_sample_warning(bits: u16) -> Option<String> {
    (bits < 8).then(|| format!("the header gives {bits} bits per sample; read as 8-bit samples, the whole byte each is stored in"))
}
