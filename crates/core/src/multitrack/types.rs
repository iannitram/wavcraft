//! Pure data types, error type, and formatting/validation helpers for [`super::Multitrack`].

use soundcraft_model::{BitDepthSetting, ChannelFormat, MAX_NAME_CHARS, truncate_chars};

/// Why a multitrack edit was refused. The text is shown to the user.
#[derive(Debug, Clone, PartialEq)]
pub struct MtError(pub String);

impl std::fmt::Display for MtError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MtError {}

pub(super) fn err<T>(s: impl Into<String>) -> Result<T, MtError> {
    Err(MtError(s.into()))
}

/// The bit depths a new session offers.
pub fn bit_depth_from_bits(bits: u32) -> Option<BitDepthSetting> {
    match bits {
        16 => Some(BitDepthSetting::Int16),
        24 => Some(BitDepthSetting::Int24),
        32 => Some(BitDepthSetting::Float32),
        _ => None,
    }
}

/// The bit depth as a number (32 means 32-bit float).
pub fn bits_of(d: BitDepthSetting) -> u32 {
    match d {
        BitDepthSetting::Int16 => 16,
        BitDepthSetting::Int24 => 24,
        BitDepthSetting::Float32 => 32,
    }
}

/// The formats an audio track can have here: the model has many more, these three are offered.
pub const TRACK_FORMATS: [ChannelFormat; 3] = [ChannelFormat::Mono, ChannelFormat::Stereo, ChannelFormat::Surround51];

/// A track format from its name: `mono`, `stereo`, `5.1` (any case; also `1`, `2`, `6` channels).
pub fn parse_track_format(s: &str) -> Result<ChannelFormat, MtError> {
    match s.trim().to_ascii_lowercase().as_str() {
        "mono" | "1" => Ok(ChannelFormat::Mono),
        "stereo" | "2" => Ok(ChannelFormat::Stereo),
        "5.1" | "6" | "surround51" => Ok(ChannelFormat::Surround51),
        other => err(format!("a track format is mono, stereo or 5.1, not {other:?}")),
    }
}

/// What [`super::Multitrack::replace_source_audio`] did to the clips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceChange {
    pub old_frames: u64,
    pub new_frames: u64,
    /// Clips shortened to the new source end.
    pub trimmed: usize,
    /// Clips removed because the source no longer reaches their offset.
    pub removed: usize,
}

/// What a clip is, for the Essential Sound tools (f123, roadmap C215). A clip has at most one
/// type; none is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioType {
    Dialogue,
    Music,
    Sfx,
    Ambience,
}

impl AudioType {
    pub const ALL: [AudioType; 4] = [AudioType::Dialogue, AudioType::Music, AudioType::Sfx, AudioType::Ambience];

    /// The word used on the control channel and in the state line.
    pub fn key(self) -> &'static str {
        match self {
            AudioType::Dialogue => "dialogue",
            AudioType::Music => "music",
            AudioType::Sfx => "sfx",
            AudioType::Ambience => "ambience",
        }
    }

    /// The name shown in the UI.
    pub fn label(self) -> &'static str {
        match self {
            AudioType::Dialogue => "Dialogue",
            AudioType::Music => "Music",
            AudioType::Sfx => "SFX",
            AudioType::Ambience => "Ambience",
        }
    }

    /// The tag colour (our own palette, RGB).
    pub fn colour(self) -> [u8; 3] {
        match self {
            AudioType::Dialogue => [64, 156, 255],
            AudioType::Music => [176, 112, 255],
            AudioType::Sfx => [255, 160, 48],
            AudioType::Ambience => [72, 200, 140],
        }
    }

    /// A type from its word (any case); `none` is `Ok(None)`.
    pub fn parse(word: &str) -> Result<Option<AudioType>, MtError> {
        let w = word.to_ascii_lowercase();
        if w == "none" {
            return Ok(None);
        }
        AudioType::ALL
            .into_iter()
            .find(|t| t.key() == w)
            .map(Some)
            .ok_or_else(|| MtError(format!("no audio type {word:?}: dialogue, music, sfx, ambience or none")))
    }
}

/// A clip's tempo and beat metadata (roadmap C204): the tempo it was recorded at, how many
/// beats it holds, and its key as free text. All optional; `bpm` is what a later "follow the
/// session tempo" feature (C206) stretches by.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClipTempo {
    pub bpm: Option<f64>,
    pub beats: Option<f64>,
    pub key: Option<String>,
}

/// The tempo bounds a clip may carry (BPM).
pub const BPM_RANGE: (f64, f64) = (10.0, 1000.0);

/// A change to a clip's properties; `None` leaves a field alone. For the tempo fields,
/// `Some(None)` clears them.
#[derive(Debug, Clone, Default)]
pub struct ClipProps {
    pub name: Option<String>,
    pub gain_db: Option<f32>,
    pub bpm: Option<Option<f64>>,
    pub beats: Option<Option<f64>>,
    pub key: Option<Option<String>>,
}

pub(super) fn clean_name(name: &str) -> Result<String, MtError> {
    let mut n = name.trim().to_string();
    if n.is_empty() {
        return err("a name cannot be empty");
    }
    truncate_chars(&mut n, MAX_NAME_CHARS);
    Ok(n)
}
