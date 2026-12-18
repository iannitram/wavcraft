//! Intermediate parsed XML structures for SESX 1.9 sessions.

use soundcraft_model::time::Samples;
use soundcraft_model::{AutomationMode, BitDepthSetting, ChannelFormat, Fade};

#[derive(Default)]
pub(in crate::sesx) struct RawFile {
    pub(in crate::sesx) id: String,
    pub(in crate::sesx) relative_path: String,
    pub(in crate::sesx) absolute_path: String,
}

#[derive(Default)]
pub(in crate::sesx) struct RawKeyframe {
    pub(in crate::sesx) offset: i64,
    pub(in crate::sesx) value: f32,
}

#[derive(Default)]
pub(in crate::sesx) struct RawClip {
    pub(in crate::sesx) name: String,
    pub(in crate::sesx) file_id: String,
    pub(in crate::sesx) start_point: i64,
    pub(in crate::sesx) end_point: i64,
    pub(in crate::sesx) source_in_point: i64,
    pub(in crate::sesx) source_out_point: i64,
    pub(in crate::sesx) hue: f32,
    pub(in crate::sesx) locked_in_time: bool,
    pub(in crate::sesx) gain_db: f32,
    pub(in crate::sesx) gain_env: Vec<(Samples, f32)>,
    pub(in crate::sesx) muted: bool,
    pub(in crate::sesx) fade_in: Fade,
    pub(in crate::sesx) fade_out: Fade,
    pub(in crate::sesx) rack_xml: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::sesx) enum RawTrackKind {
    Audio,
    Bus,
    Master,
}

pub(in crate::sesx) struct RawTrack {
    pub(in crate::sesx) kind: RawTrackKind,
    pub(in crate::sesx) xml_id: String,
    pub(in crate::sesx) name: String,
    pub(in crate::sesx) format: ChannelFormat,
    pub(in crate::sesx) hue: f32,
    pub(in crate::sesx) height_px: f32,
    pub(in crate::sesx) hidden: bool,
    pub(in crate::sesx) solo: bool,
    pub(in crate::sesx) solo_safe: bool,
    pub(in crate::sesx) record_arm: bool,
    pub(in crate::sesx) input_monitor: bool,
    pub(in crate::sesx) auto_mode: AutomationMode,
    pub(in crate::sesx) output_type: String,
    pub(in crate::sesx) output_id: String,
    pub(in crate::sesx) volume_db: f32,
    pub(in crate::sesx) mute: bool,
    pub(in crate::sesx) pan_pct: f32,
    pub(in crate::sesx) vol_kfs: Vec<RawKeyframe>,
    pub(in crate::sesx) pan_kfs: Vec<RawKeyframe>,
    pub(in crate::sesx) mute_kfs: Vec<RawKeyframe>,
    pub(in crate::sesx) clips: Vec<RawClip>,
    pub(in crate::sesx) rack_xml: Option<String>,
    pub(in crate::sesx) eq_xml: Option<String>,
}

impl RawTrack {
    /// Create a `RawTrack` with SESX default track geometry, routing, and mixer values.
    pub(super) fn new(kind: RawTrackKind, xml_id: String) -> Self {
        Self {
            kind,
            xml_id,
            name: String::new(),
            format: ChannelFormat::Stereo,
            hue: -1.0,
            height_px: 96.0,
            hidden: false,
            solo: false,
            solo_safe: false,
            record_arm: false,
            input_monitor: false,
            auto_mode: AutomationMode::Read,
            output_type: String::new(),
            output_id: String::new(),
            volume_db: 0.0,
            mute: false,
            pan_pct: 0.0,
            vol_kfs: Vec::new(),
            pan_kfs: Vec::new(),
            mute_kfs: Vec::new(),
            clips: Vec::new(),
            rack_xml: None,
            eq_xml: None,
        }
    }
}

pub(in crate::sesx) struct RawSesx {
    pub(in crate::sesx) app_version: String,
    pub(in crate::sesx) app_build: String,
    pub(in crate::sesx) sample_rate: u32,
    pub(in crate::sesx) bit_depth: BitDepthSetting,
    pub(in crate::sesx) master_format: ChannelFormat,
    pub(in crate::sesx) playhead: i64,
    pub(in crate::sesx) smpte_start: i64,
    pub(in crate::sesx) sel_start: i64,
    pub(in crate::sesx) sel_dur: i64,
    pub(in crate::sesx) bpm: f64,
    pub(in crate::sesx) beats_per_bar: u8,
    pub(in crate::sesx) note_length: u8,
    pub(in crate::sesx) tracks: Vec<RawTrack>,
    pub(in crate::sesx) files: Vec<RawFile>,
    pub(in crate::sesx) audio_device_xml: Option<String>,
    pub(in crate::sesx) metronome_xml: Option<String>,
    pub(in crate::sesx) properties_xml: Option<String>,
    pub(in crate::sesx) xmp_xml: Option<String>,
    pub(in crate::sesx) clip_groups_xml: Option<String>,
}

impl Default for RawSesx {
    /// Create a `RawSesx` initialized with default SESX 1.9 session settings (48 kHz, 32-bit float stereo).
    fn default() -> Self {
        Self {
            app_version: "25.0".to_string(),
            app_build: "25.0.0.0".to_string(),
            sample_rate: 48_000,
            bit_depth: BitDepthSetting::Float32,
            master_format: ChannelFormat::Stereo,
            playhead: 0,
            smpte_start: 0,
            sel_start: 0,
            sel_dur: 0,
            bpm: 0.0,
            beats_per_bar: 4,
            note_length: 4,
            tracks: Vec::new(),
            files: Vec::new(),
            audio_device_xml: None,
            metronome_xml: None,
            properties_xml: None,
            xmp_xml: None,
            clip_groups_xml: None,
        }
    }
}
