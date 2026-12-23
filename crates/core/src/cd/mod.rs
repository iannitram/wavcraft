//! CD Layout (f121, roadmap C241): an ordered list of tracks for an audio CD, each with a pause
//! before it, a title, a performer and an ISRC; the disc's total time against the 74 or 80
//! minute limit; and the export as ONE WAV (44.1 kHz, 16-bit, stereo) plus a CUE sheet.
//!
//! Timing is in CD frames (75 a second, 588 sample frames each at 44.1 kHz). Every track's audio
//! is padded with silence to a whole number of CD frames, so each `INDEX` in the CUE sheet is
//! exact to the frame. The export streams: sources are read 64 K frames at a time through
//! [`DocState::read`], converted on the way (channels, sample rate by linear interpolation),
//! and written with the save's own temporary file ([`crate::save`]), so a failed export leaves
//! nothing half written. The ISRC checks are the validators in [`codes`].
//! **Burning a disc is out of scope** (C243); the files are what a burning
//! program takes. CD-Text is not written (C244); titles and performers go in the CUE sheet only.

pub mod codes;
mod export;
pub mod fade;
mod layout;
mod types;

pub use codes::{is_valid_isrc as isrc_valid, normalize_isrc as isrc_normalize};
use types::err;
pub use types::{
    CD_RATE, CdError, CdLayout, CdTrack, DiscLimit, Exported, FIRST_PAUSE_SECS, FRAMES_PER_SEC, MAX_PAUSE_SECS, Place, SAMPLES_PER_FRAME, format_msf,
    pause_frames,
};
