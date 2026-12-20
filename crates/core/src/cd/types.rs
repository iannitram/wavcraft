//! Core CD layout constants, error type, timing helpers, and data structures.

use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use crate::doc::DocState;

pub const CD_RATE: u32 = 44_100;
/// Sample frames in one CD frame (1/75 s).
pub const SAMPLES_PER_FRAME: u64 = 588;
pub const FRAMES_PER_SEC: u64 = 75;
/// The pause before the first track (and the default start of the disc).
pub const FIRST_PAUSE_SECS: f64 = 2.0;
/// The longest pause a track may be given.
pub const MAX_PAUSE_SECS: f64 = 60.0;

/// Why a layout change or an export was refused.
#[derive(Debug)]
pub struct CdError(pub String);

impl fmt::Display for CdError {
    /// Write the error message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CdError {}

impl From<io::Error> for CdError {
    /// Convert an I/O error into a `CdError`.
    fn from(e: io::Error) -> Self {
        CdError(e.to_string())
    }
}

/// Construct a `CdError` result from a message.
pub(super) fn err<T>(s: impl Into<String>) -> Result<T, CdError> {
    Err(CdError(s.into()))
}

/// The disc's capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscLimit {
    Min74,
    Min80,
}

impl DiscLimit {
    /// Capacity in whole minutes.
    pub fn minutes(self) -> u64 {
        match self {
            DiscLimit::Min74 => 74,
            DiscLimit::Min80 => 80,
        }
    }

    /// The limit in CD frames.
    pub fn frames(self) -> u64 {
        self.minutes() * 60 * FRAMES_PER_SEC
    }
}

/// `mm:ss:ff` for a count of CD frames (minutes may pass 99 on a long layout).
pub fn format_msf(frames: u64) -> String {
    format!("{:02}:{:02}:{:02}", frames / (FRAMES_PER_SEC * 60), frames / FRAMES_PER_SEC % 60, frames % FRAMES_PER_SEC)
}

/// A pause in seconds as whole CD frames.
pub fn pause_frames(secs: f64) -> u64 {
    (secs * FRAMES_PER_SEC as f64).round() as u64
}

/// One track of the layout.
#[derive(Clone)]
pub struct CdTrack {
    pub source: Arc<DocState>,
    /// Where the audio came from (a file name or a document's name), for the list.
    pub name: String,
    pub pause_secs: f64,
    pub title: String,
    pub performer: String,
    /// As typed; checked by [`isrc_valid`] (empty is allowed: no ISRC).
    pub isrc: String,
}

impl CdTrack {
    /// Samples at 44.1 kHz once converted.
    pub fn cd_samples(&self) -> u64 {
        let (len, rate) = (u128::from(self.source.len_frames()), u128::from(self.source.sample_rate()));
        ((len * u128::from(CD_RATE) + rate / 2) / rate) as u64
    }

    /// Whole CD frames of audio (the conversion padded with silence to a frame boundary).
    pub fn cd_frames(&self) -> u64 {
        self.cd_samples().div_ceil(SAMPLES_PER_FRAME)
    }

    /// What export changes about this source, or `None` when it is 44.1 kHz stereo already.
    pub fn conversion(&self) -> Option<String> {
        let (rate, ch) = (self.source.sample_rate(), self.source.channel_count());
        let mut parts = Vec::new();
        if rate != CD_RATE {
            parts.push(format!("{rate} Hz to 44100 Hz (linear interpolation)"));
        }
        match ch {
            2 => {}
            1 => parts.push("mono to stereo".to_string()),
            n => parts.push(format!("{n} channels to the first two")),
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

/// Where a track sits on the disc, in CD frames from the start of the WAV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// `INDEX 00`: the start of the pause (`None` when there is none).
    pub index00: Option<u64>,
    /// `INDEX 01`: the start of the audio.
    pub index01: u64,
    pub frames: u64,
}

/// The track list and the disc's capacity.
pub struct CdLayout {
    pub tracks: Vec<CdTrack>,
    pub limit: DiscLimit,
}

impl Default for CdLayout {
    /// An empty 80-minute CD layout.
    fn default() -> Self {
        CdLayout { tracks: Vec::new(), limit: DiscLimit::Min80 }
    }
}

/// What an export made.
#[derive(Debug)]
pub struct Exported {
    pub wav: PathBuf,
    pub cue: PathBuf,
    pub total_frames: u64,
    pub warnings: Vec<String>,
}
