//! Multitrack basics (f103, roadmap C074/C097): a session of audio tracks with clips, built on
//! SoundCraft's session model (`soundcraft-model`). This module owns no data format of its own:
//! the session, its tracks, clips and sources are the model's, and its save format is the model's
//! JSON (`Session::to_json`). What lives here is the editing vocabulary the app and the control
//! channel share: make a session, add / remove / rename tracks, set mute / solo / volume, and put
//! a file or an open document on a track as a clip.
//!
//! Memory: the model keeps a clip's audio in RAM (`SourcePool`), so an import is capped
//! ([`MAX_IMPORT_SAMPLES`]) and longer files are refused with a message. They wait for the
//! disk-backed source trait being added to the fork (issue #302).

use std::collections::{BTreeMap, HashMap};

pub use soundcraft_audio_io::AudioBuffer as ModelBuffer;
use soundcraft_model::time::SampleRate;
use soundcraft_model::{BitDepthSetting, ChannelFormat, ClipId, Session, TrackKind};

pub mod automation;
pub mod automation_shape;
mod buses_mixer;
pub mod clip_ops;
mod clip_queries;
mod clip_types;
mod markers;
mod media;
mod session_state;
mod tracks;
mod types;
mod video;

pub use media::{MAX_IMPORT_FILE_BYTES, MAX_IMPORT_SAMPLES, MAX_SESSION_MEDIA_SAMPLES, fit_channels};
pub(crate) use media::{MediaBudget, read_audio_file, resample_model_buffer};
pub use soundcraft_model;
pub use types::{AudioType, BPM_RANGE, ClipProps, ClipTempo, MtError, SourceChange, TRACK_FORMATS, bit_depth_from_bits, bits_of, parse_track_format};
use types::{clean_name, err};
pub use video::{VideoMeta, VideoShot};

pub mod invert;
pub mod marker_export;
pub mod master_mode;
pub mod notes;
pub mod properties;
pub mod reorder;
pub mod split;
pub mod timeline;
pub mod track_height;
pub mod track_info;

#[cfg(test)]
mod clip_import_tests;
#[cfg(test)]
mod format_master_tests;
#[cfg(test)]
mod render_source_tests;
#[cfg(test)]
mod session_tests;
#[cfg(test)]
mod types_markers_tests;

/// A multitrack session being edited.
pub struct Multitrack {
    pub session: Session,
    /// The recorded takes placed so far (f120), oldest first.
    pub takes: Vec<crate::mtrecord::TakeInfo>,
    /// Punch in/out (f126): the range, whether it is on, and the pre-roll in frames.
    pub punch: crate::mtrecord::Punch,
    /// The session file this was opened from or last saved to (f117).
    pub file: Option<std::path::PathBuf>,
    /// Tempo / beat metadata per clip (f119). The pinned model's `Clip` has no such field, so it
    /// lives beside the session until the fork adds one; see [`ClipTempo`].
    pub tempo_meta: BTreeMap<ClipId, ClipTempo>,
    /// Audio types by clip (f123). The model's `Clip` has no type field, so this is a side map: it is
    /// not part of the model's session JSON and is not saved yet (it waits for a model field or
    /// the session-file work). Entries die with their clip. `pub(crate)` so the session file can build the struct.
    pub(crate) clip_types: HashMap<ClipId, AudioType>,
    /// Show only clips of this type in the Multitrack view (`None` shows all).
    pub type_filter: Option<AudioType>,
    /// Preserved host-specific XML blocks when opened from a `.sesx` session, so saving back to
    /// `.sesx` keeps plugin racks, device maps, and XMP metadata intact alongside edits.
    pub sesx_meta: Option<crate::sesx::SesxPassthrough>,
}

impl Multitrack {
    /// A new, empty session with a stereo master. The rate must be 8 kHz to 768 kHz; an empty name is refused.
    pub fn new(name: &str, rate_hz: u32, depth: BitDepthSetting) -> Result<Multitrack, MtError> {
        Multitrack::new_with_master(name, rate_hz, depth, ChannelFormat::Stereo)
    }

    /// A new, empty session whose master track has the given format: stereo or 5.1 (`Surround51`).
    /// The format is kept in the session model (the master track and the first output path).
    /// The rate must be 8 kHz to 768 kHz; an empty name is refused.
    pub fn new_with_master(name: &str, rate_hz: u32, depth: BitDepthSetting, master: ChannelFormat) -> Result<Multitrack, MtError> {
        if !matches!(master, ChannelFormat::Stereo | ChannelFormat::Surround51) {
            return err("a session's master is stereo or 5.1");
        }
        let name = clean_name(name)?;
        let rate = SampleRate::new(rate_hz).map_err(|_| MtError(format!("a session's sample rate must be 8000 to 768000 Hz, not {rate_hz}")))?;
        let mut session = Session::new(name, rate);
        session.bit_depth = depth;
        let punch = crate::mtrecord::Punch::new(rate.samples(crate::mtrecord::DEFAULT_PREROLL_S));
        // The Mixer panel's master strip (f113), in the chosen format (f118); the audio-track views skip it.
        session.add_track(TrackKind::Master, master, None);
        if let Some(o) = session.outputs.first_mut() {
            o.format = master;
        }
        Ok(Multitrack {
            session,
            takes: Vec::new(),
            punch,
            tempo_meta: BTreeMap::new(),
            file: None,
            clip_types: HashMap::new(),
            type_filter: None,
            sesx_meta: None,
        })
    }

    /// Session display name.
    pub fn name(&self) -> &str {
        &self.session.name
    }

    /// Session sample rate in Hz.
    pub fn rate(&self) -> u32 {
        self.session.sample_rate.hz()
    }
}
