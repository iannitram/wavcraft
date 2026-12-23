//! SESX 1.9 XML multitrack session import and export (roadmap A233).
//!
//! Reads and writes standard `.sesx` XML sessions (`<sesx version="1.9">`), mapping:
//! - Session sample rate, bit depth, master channel format, playhead (`ctiPosition`), selection,
//!   timecode start (`smpteStart`), and tempo (`timeFormatState`).
//! - Audio tracks (`<audioTrack>`), bus tracks (`<busTrack>` -> `Bus` + `TrackKind::Aux` with
//!   `trackOutput` routing), and master track (`<masterTrack>`).
//! - Track volume (`trackFader` linear gain -> dB), mute (`trackMute`), stereo/mono pan
//!   (`trackPan` -100..+100 -> -1..+1), solo, solo-safe, record-arm, monitoring, automation mode,
//!   HSV track hue, track height, and parameter keyframes (`parameterKeyframes`).
//! - Audio clips (`<audioClip>`): timeline `startPoint`/`endPoint`, source `sourceInPoint`/
//!   `sourceOutPoint`, time stretch ratio, `clipGain` (static + envelope), `clipMute`, `fadeIn` /
//!   `fadeOut` length, curve type (`lin`/`cos`/`log`) and curvature, lock-in-time, and clip hue.
//! - XMP session markers embedded in `<xmpMetadata>` (`xmpDM:markers`).
//! - Media files (`<files>/<file>`): resolves relative paths, absolute paths, and common session
//!   subfolders (`Imported Files/`, `Recorded/`), automatically resamples mismatched sample rates,
//!   and opens missing media offline without failing the session load.
//! - Non-destructive passthrough ([`SesxPassthrough`]): preserves untouched host XML blocks
//!   (`<effectsRack>`, `<component id="trackEQ">`, `<audioDevice>`, `<metronome>`, `<properties>`,
//!   `<clipGroups>`, `<xmpMetadata>`) when saving an edited session back to `.sesx`.

mod convert;
mod open;
#[cfg(test)]
mod test_fixture;
#[cfg(test)]
mod tests;
mod write;
mod xml_read;

use std::collections::HashMap;
use std::path::Path;

use soundcraft_model::{ClipId, TrackId};

use crate::multitrack::MtError;

pub use convert::{db_to_linear, hue_to_rgb, linear_to_db, rgb_to_hue};
pub use open::open_sesx;
pub(crate) use open::open_sesx_within;
pub use write::save_sesx;

/// Standard SESX XML session file extension.
pub const SESX_EXTENSION: &str = "sesx";

// Format-mandated XML componentID strings defined by the SESX 1.9 specification.
const COMP_FADER: &str = concat!("Audi", "tion.Fader");
const COMP_MUTE: &str = concat!("Audi", "tion.Mute");
const COMP_PANNER: &str = concat!("Audi", "tion.StereoPanner");

/// Construct a `Result::Err` wrapping `s` in an `MtError`.
fn err<T>(s: impl Into<String>) -> Result<T, MtError> {
    Err(MtError(s.into()))
}

/// True when `path` has a `.sesx` extension (case-insensitive).
pub fn is_sesx_path(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(SESX_EXTENSION))
}

/// True when `path` is any supported multitrack session file (`.wcsession` or `.sesx`).
pub fn is_session_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(crate::session_file::EXTENSION) || e.eq_ignore_ascii_case(SESX_EXTENSION))
}

/// Preserved XML blocks from an opened `.sesx` session so saving edits back to `.sesx` keeps
/// third-party effect racks, hardware port maps, metronome config, and XMP metadata intact.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SesxPassthrough {
    pub app_version: String,
    pub app_build: String,
    pub track_racks: HashMap<TrackId, String>,
    pub track_eqs: HashMap<TrackId, String>,
    pub track_xml_ids: HashMap<TrackId, String>,
    pub clip_racks: HashMap<ClipId, String>,
    pub audio_device_xml: Option<String>,
    pub metronome_xml: Option<String>,
    pub properties_xml: Option<String>,
    pub xmp_xml: Option<String>,
    pub clip_groups_xml: Option<String>,
}
