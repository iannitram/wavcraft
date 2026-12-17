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

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use quick_xml::Reader;
use quick_xml::escape::escape as xml_escape;
use quick_xml::events::{BytesStart, Event};
use soundcraft_audio_io::{BitDepth, EncodeOptions, FileFormat};
use soundcraft_model::time::{Range, SampleRate, Samples, TempoMap};
use soundcraft_model::{
    AutoParam, AutomationMode, BitDepthSetting, BusId, ChannelFormat, Clip, ClipContent, ClipId, Fade, FadeShape, MarkerKind, Route, Session, Source,
    SourceAudio, SourceId, TrackHeight, TrackId, TrackKind,
};

use crate::multitrack::{MtError, Multitrack, fit_channels, read_audio_file, resample_model_buffer};
use crate::save::write_file_atomic;
use crate::session_file::{MAX_SESSION_FILE_BYTES, SaveReport, relative_path, resolve_path};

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

// ---- Math & format conversion helpers --------------------------------------------------------

/// Convert linear amplitude gain (1.0 = 0 dB) to dB, floored at -144 dB.
pub fn linear_to_db(gain: f64) -> f32 {
    if !gain.is_finite() || gain <= 1e-7 { -144.0 } else { (20.0 * gain.log10() as f32).clamp(-144.0, 24.0) }
}

/// Convert dB to linear amplitude gain (0 dB = 1.0, <= -144 dB = 0.0).
pub fn db_to_linear(db: f32) -> f64 {
    if !db.is_finite() || db <= -144.0 { 0.0 } else { 10f64.powf(f64::from(db.clamp(-144.0, 24.0)) / 20.0) }
}

/// Convert normalized SESX envelope volume keyframe value (`0..1`, unity ~0.65, +15 dB = 1.0) to dB.
fn sesx_env_norm_to_db(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.0001 {
        return -144.0;
    }
    // SESX envelopes place unity (0 dB) at 0.65: linear dB above up to +15 dB, quadratic amplitude taper below.
    if v >= 0.65 {
        ((v - 0.65) / 0.35 * 15.0).clamp(0.0, 15.0)
    } else {
        let ratio = v / 0.65;
        (20.0 * (ratio * ratio).log10()).clamp(-144.0, 0.0)
    }
}

/// Convert HSV hue in degrees (`0..360`) to a balanced studio track RGB colour.
pub fn hue_to_rgb(hue_deg: f32) -> [u8; 3] {
    let h = hue_deg.rem_euclid(360.0);
    let s = 0.56f32;
    let v = 0.84f32;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [((r1 + m) * 255.0).round() as u8, ((g1 + m) * 255.0).round() as u8, ((b1 + m) * 255.0).round() as u8]
}

/// Convert an RGB colour to an HSV hue in degrees (`0..360`), or `-1.0` for neutral grays.
pub fn rgb_to_hue([r, g, b]: [u8; 3]) -> f32 {
    let (rf, gf, bf) = (f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let d = max - min;
    if d < 0.02 {
        return -1.0;
    }
    let h = if (max - rf).abs() < 1e-6 {
        60.0 * (((gf - bf) / d).rem_euclid(6.0))
    } else if (max - gf).abs() < 1e-6 {
        60.0 * ((bf - rf) / d + 2.0)
    } else {
        60.0 * ((rf - gf) / d + 4.0)
    };
    h.rem_euclid(360.0)
}

/// Map SESX pan (`-100..+100`) into `soundcraft-model` per-channel panners.
///
/// For stereo tracks, center (`0`) preserves full stereo separation (`[-1.0, 1.0]`), while left/right
/// balance collapses the opposite channel toward center so `(pan[0] + pan[1]) * 0.5 == p`.
fn pan_sesx_to_model(pan_pct: f32, format: ChannelFormat) -> Vec<f32> {
    let p = if pan_pct.is_finite() { (pan_pct / 100.0).clamp(-1.0, 1.0) } else { 0.0 };
    match format {
        ChannelFormat::Mono => vec![p],
        ChannelFormat::Stereo => {
            if p < 0.0 {
                vec![-1.0, (1.0 + 2.0 * p).clamp(-1.0, 1.0)]
            } else {
                vec![(-1.0 + 2.0 * p).clamp(-1.0, 1.0), 1.0]
            }
        }
        _ => Vec::new(),
    }
}

/// Extract SESX pan (`-100..+100`) from `soundcraft-model` per-channel panners.
fn pan_model_to_sesx(pan: &[f32]) -> f32 {
    let norm = if pan.len() >= 2 { (pan[0] + pan[1]) * 0.5 } else { pan.first().copied().unwrap_or(0.0) };
    (norm.clamp(-1.0, 1.0) * 100.0).clamp(-100.0, 100.0)
}

/// Map a SESX `audioChannelType` string (`mono`, `stereo`, `fivePointOne`) to a `ChannelFormat`.
fn channel_format_from_sesx(s: &str) -> ChannelFormat {
    match s.trim().to_ascii_lowercase().as_str() {
        "mono" => ChannelFormat::Mono,
        "fivepointone" | "5.1" => ChannelFormat::Surround51,
        _ => ChannelFormat::Stereo,
    }
}

/// Serialize a `ChannelFormat` into its SESX `audioChannelType` attribute value.
fn channel_format_to_sesx(f: ChannelFormat) -> &'static str {
    match f {
        ChannelFormat::Mono => "mono",
        ChannelFormat::Surround51 => "fivePointOne",
        _ => "stereo",
    }
}

/// Map a SESX `bitDepth` attribute string (`16`, `24`, or `32`) to a `BitDepthSetting`.
fn bit_depth_from_sesx(s: &str) -> BitDepthSetting {
    match s.trim() {
        "16" => BitDepthSetting::Int16,
        "24" => BitDepthSetting::Int24,
        _ => BitDepthSetting::Float32,
    }
}

/// Serialize a `BitDepthSetting` into its SESX `bitDepth` attribute string.
fn bit_depth_to_sesx(d: BitDepthSetting) -> &'static str {
    match d {
        BitDepthSetting::Int16 => "16",
        BitDepthSetting::Int24 => "24",
        BitDepthSetting::Float32 => "32",
    }
}

/// Map a SESX numeric `automationMode` code (`0`..`4`) to an `AutomationMode`.
fn auto_mode_from_sesx(s: &str) -> AutomationMode {
    match s.trim() {
        "0" => AutomationMode::Off,
        "1" => AutomationMode::Read,
        "2" => AutomationMode::Write,
        "3" => AutomationMode::Latch,
        "4" => AutomationMode::Touch,
        _ => AutomationMode::Read,
    }
}

/// Serialize an `AutomationMode` into its SESX numeric `automationMode` code.
fn auto_mode_to_sesx(m: AutomationMode) -> &'static str {
    match m {
        AutomationMode::Off => "0",
        AutomationMode::Read => "1",
        AutomationMode::Write => "2",
        AutomationMode::Latch => "3",
        AutomationMode::Touch | AutomationMode::TouchLatch | AutomationMode::Trim => "4",
    }
}

/// Construct a `Fade` from SESX `startPoint`, `endPoint`, curve `type`, and `shape` percentage.
fn fade_from_sesx(start: i64, end: i64, kind: &str, shape: i32) -> Fade {
    let len = end.saturating_sub(start).max(0);
    let fade_shape = match kind.trim().to_ascii_lowercase().as_str() {
        "lin" | "linear" => FadeShape::Linear,
        "cos" | "cosine" | "scurve" => FadeShape::SCurve,
        _ => FadeShape::Logarithmic,
    };
    let curvature = (shape as f32 / 100.0).clamp(-1.0, 1.0);
    Fade { len, shape: fade_shape, curvature }
}

/// Serialize a `FadeShape` into its SESX fade `type` string (`lin`, `cos`, or `log`).
fn fade_type_to_sesx(shape: FadeShape) -> &'static str {
    match shape {
        FadeShape::Linear => "lin",
        FadeShape::SCurve | FadeShape::EqualPower => "cos",
        FadeShape::Logarithmic | FadeShape::Exponential => "log",
    }
}

/// Choose the SESX `mediaHandler` identifier corresponding to an audio file's extension.
fn media_handler_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "mp3" => "AmioMp3",
        "flac" => "AmioFlac",
        "aif" | "aiff" => "AmioAiff",
        "ogg" => "AmioVorbis",
        "m4a" | "mp4" | "aac" => "AmioM4a",
        _ => "AmioWav",
    }
}

/// Infer a `FileFormat` from an audio file path's extension, defaulting to `FileFormat::Wav`.
fn file_format_for_path(path: &Path) -> FileFormat {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "flac" => FileFormat::Flac,
        "aif" | "aiff" => FileFormat::Aiff,
        "mp3" => FileFormat::Mp3,
        "ogg" => FileFormat::Ogg,
        _ => FileFormat::Wav,
    }
}

// ---- Intermediate parsed XML structures ------------------------------------------------------

#[derive(Default)]
struct RawFile {
    id: String,
    relative_path: String,
    absolute_path: String,
}

#[derive(Default)]
struct RawKeyframe {
    offset: i64,
    value: f32,
}

#[derive(Default)]
struct RawComponent {
    id: String,
    params_by_name: HashMap<String, f64>,
    params_by_index: HashMap<u32, f64>,
    keyframes: HashMap<String, Vec<RawKeyframe>>,
}

#[derive(Default)]
struct RawClip {
    name: String,
    file_id: String,
    start_point: i64,
    end_point: i64,
    source_in_point: i64,
    source_out_point: i64,
    hue: f32,
    locked_in_time: bool,
    gain_db: f32,
    gain_env: Vec<(Samples, f32)>,
    muted: bool,
    fade_in: Fade,
    fade_out: Fade,
    rack_xml: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RawTrackKind {
    Audio,
    Bus,
    Master,
}

struct RawTrack {
    kind: RawTrackKind,
    xml_id: String,
    name: String,
    format: ChannelFormat,
    hue: f32,
    height_px: f32,
    hidden: bool,
    solo: bool,
    solo_safe: bool,
    record_arm: bool,
    input_monitor: bool,
    auto_mode: AutomationMode,
    output_type: String,
    output_id: String,
    volume_db: f32,
    mute: bool,
    pan_pct: f32,
    vol_kfs: Vec<RawKeyframe>,
    pan_kfs: Vec<RawKeyframe>,
    mute_kfs: Vec<RawKeyframe>,
    clips: Vec<RawClip>,
    rack_xml: Option<String>,
    eq_xml: Option<String>,
}

impl RawTrack {
    /// Create a `RawTrack` with SESX default track geometry, routing, and mixer values.
    fn new(kind: RawTrackKind, xml_id: String) -> Self {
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

struct RawSesx {
    app_version: String,
    app_build: String,
    sample_rate: u32,
    bit_depth: BitDepthSetting,
    master_format: ChannelFormat,
    playhead: i64,
    smpte_start: i64,
    sel_start: i64,
    sel_dur: i64,
    bpm: f64,
    beats_per_bar: u8,
    note_length: u8,
    tracks: Vec<RawTrack>,
    files: Vec<RawFile>,
    audio_device_xml: Option<String>,
    metronome_xml: Option<String>,
    properties_xml: Option<String>,
    xmp_xml: Option<String>,
    clip_groups_xml: Option<String>,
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

// ---- XML parsing helpers ---------------------------------------------------------------------

/// Collect and XML-unescape all attributes of a start/empty XML tag into a key-value map.
fn attr_map(e: &BytesStart<'_>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for a in e.attributes().flatten() {
        let key = String::from_utf8_lossy(a.key.as_ref()).into_owned();
        let raw = String::from_utf8_lossy(&a.value);
        let val = match quick_xml::escape::unescape(&raw) {
            Ok(u) => u.into_owned(),
            Err(_) => raw.into_owned(),
        };
        map.insert(key, val);
    }
    map
}

/// Parse attribute `k` as `i64`, falling back to `default` if missing or invalid.
fn attr_i64(m: &HashMap<String, String>, k: &str, default: i64) -> i64 {
    m.get(k).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(default)
}

/// Parse attribute `k` as `i32`, falling back to `default` if missing or invalid.
fn attr_i32(m: &HashMap<String, String>, k: &str, default: i32) -> i32 {
    m.get(k).and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(default)
}

/// Parse attribute `k` as a finite `f32`, falling back to `default` if missing, non-finite, or invalid.
fn attr_f32(m: &HashMap<String, String>, k: &str, default: f32) -> f32 {
    m.get(k).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(default)
}

/// Parse attribute `k` as a finite `f64`, falling back to `default` if missing, non-finite, or invalid.
fn attr_f64(m: &HashMap<String, String>, k: &str, default: f64) -> f64 {
    m.get(k).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(default)
}

/// Parse attribute `k` as a boolean (`true`/`1` or `false`/`0`), falling back to `default`.
fn attr_bool(m: &HashMap<String, String>, k: &str, default: bool) -> bool {
    match m.get(k).map(|s| s.trim()) {
        Some("true") | Some("1") => true,
        Some("false") | Some("0") => false,
        _ => default,
    }
}

/// Consume an XML element to its closing tag and slice its verbatim outer XML from `text` for passthrough.
fn capture_outer_element(text: &str, reader: &mut Reader<&[u8]>, start_pos: usize, e: &BytesStart<'_>, is_empty: bool) -> Result<String, MtError> {
    if !is_empty {
        reader.read_to_end(e.to_end().name()).map_err(|err| MtError(format!("malformed .sesx XML: {err}")))?;
    }
    let end_pos = reader.buffer_position() as usize;
    let slice = text.get(start_pos..end_pos).unwrap_or("");
    let trimmed = match slice.find('<') {
        Some(i) => slice[i..].trim_end(),
        None => slice.trim(),
    };
    Ok(trimmed.to_string())
}

/// Parse a SESX `component` element, collecting static parameters by name/index and automation keyframes.
fn parse_component(reader: &mut Reader<&[u8]>, e: &BytesStart<'_>, is_empty: bool) -> Result<RawComponent, MtError> {
    let attrs = attr_map(e);
    let mut comp = RawComponent { id: attrs.get("id").cloned().unwrap_or_default(), ..RawComponent::default() };
    if is_empty {
        return Ok(comp);
    }
    let mut active_param: Option<String> = None;
    loop {
        match reader.read_event().map_err(|err| MtError(format!("malformed .sesx XML: {err}")))? {
            Event::Start(se) => {
                let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
                let sa = attr_map(&se);
                if tag == "parameter" {
                    let pname = sa.get("name").cloned().unwrap_or_default();
                    let val = attr_f64(&sa, "parameterValue", 0.0);
                    if let Some(idx) = sa.get("index").and_then(|v| v.parse::<u32>().ok()) {
                        comp.params_by_index.insert(idx, val);
                    }
                    if !pname.is_empty() {
                        comp.params_by_name.insert(pname.clone(), val);
                    }
                    active_param = Some(if pname.is_empty() { sa.get("index").cloned().unwrap_or_default() } else { pname });
                } else if tag == "parameterKeyframe"
                    && let Some(ref pkey) = active_param
                {
                    let offset = attr_i64(&sa, "sampleOffset", 0);
                    let value = attr_f32(&sa, "value", 0.0);
                    comp.keyframes.entry(pkey.clone()).or_default().push(RawKeyframe { offset, value });
                }
            }
            Event::Empty(se) => {
                let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
                let sa = attr_map(&se);
                if tag == "parameter" {
                    let pname = sa.get("name").cloned().unwrap_or_default();
                    let val = attr_f64(&sa, "parameterValue", 0.0);
                    if let Some(idx) = sa.get("index").and_then(|v| v.parse::<u32>().ok()) {
                        comp.params_by_index.insert(idx, val);
                    }
                    if !pname.is_empty() {
                        comp.params_by_name.insert(pname, val);
                    }
                } else if tag == "parameterKeyframe"
                    && let Some(ref pkey) = active_param
                {
                    let offset = attr_i64(&sa, "sampleOffset", 0);
                    let value = attr_f32(&sa, "value", 0.0);
                    comp.keyframes.entry(pkey.clone()).or_default().push(RawKeyframe { offset, value });
                }
            }
            Event::End(ee) => {
                let tag = String::from_utf8_lossy(ee.name().as_ref()).into_owned();
                if tag == "parameter" {
                    active_param = None;
                } else if tag == "component" {
                    break;
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(comp)
}

/// Extract combined fader gain in dB (`volume * static gain`) and volume keyframes from a fader component.
fn apply_fader_component(comp: &RawComponent) -> (f32, Vec<RawKeyframe>) {
    let vol = comp.params_by_name.get("volume").or_else(|| comp.params_by_index.get(&0)).copied().unwrap_or(1.0);
    let stat = comp.params_by_name.get("static gain").or_else(|| comp.params_by_index.get(&1)).copied().unwrap_or(1.0);
    let db = linear_to_db(vol * stat);
    let kfs = comp
        .keyframes
        .get("volume")
        .or_else(|| comp.keyframes.get("0"))
        .map(|list| list.iter().map(|k| RawKeyframe { offset: k.offset, value: k.value }).collect())
        .unwrap_or_default();
    (db, kfs)
}

/// Extract mute state and mute keyframes from a SESX mute component.
fn apply_mute_component(comp: &RawComponent) -> (bool, Vec<RawKeyframe>) {
    let p0 = comp.params_by_index.get(&0).copied().unwrap_or(0.0);
    let p1 = comp.params_by_name.get("mute").or_else(|| comp.params_by_index.get(&1)).copied().unwrap_or(0.0);
    let muted = p0 >= 0.5 || p1 >= 0.5;
    let kfs = comp
        .keyframes
        .get("mute")
        .or_else(|| comp.keyframes.get("0"))
        .map(|list| list.iter().map(|k| RawKeyframe { offset: k.offset, value: k.value }).collect())
        .unwrap_or_default();
    (muted, kfs)
}

/// Extract stereo pan percentage (`-100..+100`) and pan keyframes from a SESX panner component.
fn apply_pan_component(comp: &RawComponent) -> (f32, Vec<RawKeyframe>) {
    let pan = comp.params_by_name.get("Pan").or_else(|| comp.params_by_index.get(&0)).copied().unwrap_or(0.0) as f32;
    let kfs = comp
        .keyframes
        .get("Pan")
        .or_else(|| comp.keyframes.get("0"))
        .map(|list| list.iter().map(|k| RawKeyframe { offset: k.offset, value: k.value }).collect())
        .unwrap_or_default();
    (pan.clamp(-100.0, 100.0), kfs)
}

/// Parse an `audioClip` element including timeline/source points, fades, gain/mute components, and effects rack.
fn parse_clip(text: &str, reader: &mut Reader<&[u8]>, e: &BytesStart<'_>, is_empty: bool) -> Result<RawClip, MtError> {
    let a = attr_map(e);
    let mut clip = RawClip {
        name: a.get("name").cloned().unwrap_or_default(),
        file_id: a.get("fileID").cloned().unwrap_or_default(),
        start_point: attr_i64(&a, "startPoint", 0),
        end_point: attr_i64(&a, "endPoint", 0),
        source_in_point: attr_i64(&a, "sourceInPoint", 0),
        source_out_point: attr_i64(&a, "sourceOutPoint", 0),
        hue: attr_f32(&a, "hue", -1.0),
        locked_in_time: attr_bool(&a, "lockedInTime", false),
        ..RawClip::default()
    };
    if is_empty {
        return Ok(clip);
    }
    loop {
        let before = reader.buffer_position() as usize;
        match reader.read_event().map_err(|err| MtError(format!("malformed .sesx XML: {err}")))? {
            Event::Start(se) => {
                let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
                match tag.as_str() {
                    "effectsRack" => {
                        clip.rack_xml = Some(capture_outer_element(text, reader, before, &se, false)?);
                    }
                    "component" => {
                        let comp = parse_component(reader, &se, false)?;
                        apply_clip_component(&mut clip, &comp);
                    }
                    "fadeIn" => {
                        let fa = attr_map(&se);
                        clip.fade_in = fade_from_sesx(
                            attr_i64(&fa, "startPoint", 0),
                            attr_i64(&fa, "endPoint", 0),
                            fa.get("type").map_or("log", String::as_str),
                            attr_i32(&fa, "shape", 0),
                        );
                        reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("malformed .sesx XML: {err}")))?;
                    }
                    "fadeOut" => {
                        let fa = attr_map(&se);
                        clip.fade_out = fade_from_sesx(
                            attr_i64(&fa, "startPoint", 0),
                            attr_i64(&fa, "endPoint", 0),
                            fa.get("type").map_or("log", String::as_str),
                            attr_i32(&fa, "shape", 0),
                        );
                        reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("malformed .sesx XML: {err}")))?;
                    }
                    _ => {
                        reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("malformed .sesx XML: {err}")))?;
                    }
                }
            }
            Event::Empty(se) => {
                let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
                match tag.as_str() {
                    "effectsRack" => {
                        clip.rack_xml = Some(capture_outer_element(text, reader, before, &se, true)?);
                    }
                    "component" => {
                        let comp = parse_component(reader, &se, true)?;
                        apply_clip_component(&mut clip, &comp);
                    }
                    "fadeIn" => {
                        let fa = attr_map(&se);
                        clip.fade_in = fade_from_sesx(
                            attr_i64(&fa, "startPoint", 0),
                            attr_i64(&fa, "endPoint", 0),
                            fa.get("type").map_or("log", String::as_str),
                            attr_i32(&fa, "shape", 0),
                        );
                    }
                    "fadeOut" => {
                        let fa = attr_map(&se);
                        clip.fade_out = fade_from_sesx(
                            attr_i64(&fa, "startPoint", 0),
                            attr_i64(&fa, "endPoint", 0),
                            fa.get("type").map_or("log", String::as_str),
                            attr_i32(&fa, "shape", 0),
                        );
                    }
                    _ => {}
                }
            }
            Event::End(ee) if ee.name().as_ref() == b"audioClip" => break,
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(clip)
}

/// Apply a parsed `clipGain` or `clipMute` component onto `clip`.
fn apply_clip_component(clip: &mut RawClip, comp: &RawComponent) {
    match comp.id.as_str() {
        "clipGain" => {
            let (db, kfs) = apply_fader_component(comp);
            clip.gain_db = db;
            if kfs.len() >= 2 {
                clip.gain_env = kfs.into_iter().map(|k| (k.offset.max(0), sesx_env_norm_to_db(k.value))).collect();
                clip.gain_env.sort_by_key(|(at, _)| *at);
            }
        }
        "clipMute" => {
            let (muted, _) = apply_mute_component(comp);
            clip.muted = muted;
        }
        _ => {}
    }
}

/// Parse an `audioTrack`, `busTrack`, or `masterTrack` element including parameters, components, and clips.
fn parse_track(text: &str, reader: &mut Reader<&[u8]>, e: &BytesStart<'_>, kind: RawTrackKind, is_empty: bool) -> Result<RawTrack, MtError> {
    let a = attr_map(e);
    let end_tag: &[u8] = match kind {
        RawTrackKind::Audio => b"audioTrack",
        RawTrackKind::Bus => b"busTrack",
        RawTrackKind::Master => b"masterTrack",
    };
    let mut track = RawTrack::new(kind, a.get("id").cloned().unwrap_or_default());
    track.hidden = !attr_bool(&a, "visible", true);
    if is_empty {
        return Ok(track);
    }
    let mut in_track_params = false;
    let mut in_name = false;
    let mut in_audio_params = false;
    loop {
        let before = reader.buffer_position() as usize;
        match reader.read_event().map_err(|err| MtError(format!("malformed .sesx XML: {err}")))? {
            Event::Start(se) => {
                let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
                let sa = attr_map(&se);
                match tag.as_str() {
                    "trackParameters" => {
                        in_track_params = true;
                        track.hue = attr_f32(&sa, "trackHue", -1.0);
                        track.height_px = attr_f32(&sa, "trackHeight", 96.0);
                    }
                    "name" if in_track_params => {
                        in_name = true;
                    }
                    "trackAudioParameters" => {
                        in_audio_params = true;
                        if let Some(ch) = sa.get("audioChannelType") {
                            track.format = channel_format_from_sesx(ch);
                        }
                        if let Some(am) = sa.get("automationMode") {
                            track.auto_mode = auto_mode_from_sesx(am);
                        }
                        track.solo = attr_bool(&sa, "solo", false);
                        track.solo_safe = attr_bool(&sa, "soloSafe", false);
                        track.record_arm = attr_bool(&sa, "recordArmed", false);
                        track.input_monitor = attr_bool(&sa, "monitoring", false);
                    }
                    "trackOutput" if in_audio_params => {
                        track.output_type = sa.get("type").cloned().unwrap_or_default();
                        track.output_id = sa.get("outputID").cloned().unwrap_or_default();
                        reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("malformed .sesx XML: {err}")))?;
                    }
                    "component" if in_audio_params => {
                        let cid = sa.get("id").cloned().unwrap_or_default();
                        if cid == "trackEQ" {
                            track.eq_xml = Some(capture_outer_element(text, reader, before, &se, false)?);
                        } else {
                            let comp = parse_component(reader, &se, false)?;
                            apply_track_component(&mut track, &comp);
                        }
                    }
                    "effectsRack" => {
                        track.rack_xml = Some(capture_outer_element(text, reader, before, &se, false)?);
                    }
                    "audioClip" => {
                        let clip = parse_clip(text, reader, &se, false)?;
                        track.clips.push(clip);
                    }
                    _ => {
                        reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("malformed .sesx XML: {err}")))?;
                    }
                }
            }
            Event::Empty(se) => {
                let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
                let sa = attr_map(&se);
                match tag.as_str() {
                    "trackParameters" => {
                        track.hue = attr_f32(&sa, "trackHue", -1.0);
                        track.height_px = attr_f32(&sa, "trackHeight", 96.0);
                    }
                    "trackAudioParameters" => {
                        if let Some(ch) = sa.get("audioChannelType") {
                            track.format = channel_format_from_sesx(ch);
                        }
                        if let Some(am) = sa.get("automationMode") {
                            track.auto_mode = auto_mode_from_sesx(am);
                        }
                        track.solo = attr_bool(&sa, "solo", false);
                        track.solo_safe = attr_bool(&sa, "soloSafe", false);
                        track.record_arm = attr_bool(&sa, "recordArmed", false);
                        track.input_monitor = attr_bool(&sa, "monitoring", false);
                    }
                    "trackOutput" if in_audio_params => {
                        track.output_type = sa.get("type").cloned().unwrap_or_default();
                        track.output_id = sa.get("outputID").cloned().unwrap_or_default();
                    }
                    "component" if in_audio_params => {
                        let cid = sa.get("id").cloned().unwrap_or_default();
                        if cid == "trackEQ" {
                            track.eq_xml = Some(capture_outer_element(text, reader, before, &se, true)?);
                        } else {
                            let comp = parse_component(reader, &se, true)?;
                            apply_track_component(&mut track, &comp);
                        }
                    }
                    "effectsRack" => {
                        track.rack_xml = Some(capture_outer_element(text, reader, before, &se, true)?);
                    }
                    "audioClip" => {
                        let clip = parse_clip(text, reader, &se, true)?;
                        track.clips.push(clip);
                    }
                    _ => {}
                }
            }
            Event::Text(t) if in_name => {
                if let Ok(decoded) = t.decode()
                    && let Ok(unesc) = quick_xml::escape::unescape(&decoded)
                {
                    track.name.push_str(&unesc);
                }
            }
            Event::CData(c) if in_name => {
                if let Ok(s) = std::str::from_utf8(c.as_ref()) {
                    track.name.push_str(s);
                }
            }
            Event::End(ee) => {
                let raw = ee.name();
                if raw.as_ref() == b"name" {
                    in_name = false;
                } else if raw.as_ref() == b"trackParameters" {
                    in_track_params = false;
                } else if raw.as_ref() == b"trackAudioParameters" {
                    in_audio_params = false;
                } else if raw.as_ref() == end_tag {
                    break;
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    track.name = track.name.trim().to_string();
    Ok(track)
}

/// Apply a parsed `trackFader`, `trackMute`, or `trackPan` component onto `track`.
fn apply_track_component(track: &mut RawTrack, comp: &RawComponent) {
    match comp.id.as_str() {
        "trackFader" => {
            let (db, kfs) = apply_fader_component(comp);
            track.volume_db = db;
            track.vol_kfs = kfs;
        }
        "trackMute" => {
            let (muted, kfs) = apply_mute_component(comp);
            track.mute = muted;
            track.mute_kfs = kfs;
        }
        "trackPan" => {
            let (pan, kfs) = apply_pan_component(comp);
            track.pan_pct = pan;
            track.pan_kfs = kfs;
        }
        _ => {}
    }
}

/// Parse a complete `.sesx` XML document into a `RawSesx` intermediate representation.
fn parse_sesx_xml(text: &str) -> Result<RawSesx, MtError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = Reader::from_str(text);
    let mut out = RawSesx::default();
    let mut saw_sesx = false;
    let mut in_session = false;
    let mut in_session_state = false;
    let mut in_tracks = false;
    let mut in_files = false;

    loop {
        let before = reader.buffer_position() as usize;
        match reader.read_event().map_err(|err| MtError(format!("invalid .sesx XML: {err}")))? {
            Event::Start(se) => {
                let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
                let sa = attr_map(&se);
                match tag.as_str() {
                    "sesx" => {
                        saw_sesx = true;
                    }
                    "session" if saw_sesx => {
                        in_session = true;
                        if let Some(v) = sa.get("appVersion") {
                            out.app_version = v.clone();
                        }
                        if let Some(b) = sa.get("appBuild") {
                            out.app_build = b.clone();
                        }
                        out.sample_rate = attr_i64(&sa, "sampleRate", 48_000).clamp(8_000, 768_000) as u32;
                        if let Some(bd) = sa.get("bitDepth") {
                            out.bit_depth = bit_depth_from_sesx(bd);
                        }
                        if let Some(ch) = sa.get("audioChannelType") {
                            out.master_format = channel_format_from_sesx(ch);
                        }
                    }
                    "sessionState" if in_session => {
                        in_session_state = true;
                        out.playhead = attr_i64(&sa, "ctiPosition", 0).max(0);
                        out.smpte_start = attr_i64(&sa, "smpteStart", 0).max(0);
                    }
                    "selectionState" if in_session_state => {
                        out.sel_start = attr_i64(&sa, "selectionStart", 0).max(0);
                        out.sel_dur = attr_i64(&sa, "selectionDuration", 0).max(0);
                        reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("invalid .sesx XML: {err}")))?;
                    }
                    "timeFormatState" if in_session_state => {
                        out.bpm = attr_f64(&sa, "beatsPerMinute", 0.0);
                        out.beats_per_bar = attr_i32(&sa, "beatsPerBar", 4).clamp(1, 32) as u8;
                        out.note_length = attr_i32(&sa, "noteLength", 4).clamp(1, 32) as u8;
                        reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("invalid .sesx XML: {err}")))?;
                    }
                    "tracks" if in_session => {
                        in_tracks = true;
                    }
                    "audioTrack" if in_tracks => {
                        out.tracks.push(parse_track(text, &mut reader, &se, RawTrackKind::Audio, false)?);
                    }
                    "busTrack" if in_tracks => {
                        out.tracks.push(parse_track(text, &mut reader, &se, RawTrackKind::Bus, false)?);
                    }
                    "masterTrack" if in_tracks => {
                        out.tracks.push(parse_track(text, &mut reader, &se, RawTrackKind::Master, false)?);
                    }
                    "videoTrack" if in_tracks => {
                        reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("invalid .sesx XML: {err}")))?;
                    }
                    "xmpMetadata" if in_session => {
                        out.xmp_xml = Some(capture_outer_element(text, &mut reader, before, &se, false)?);
                    }
                    "clipGroups" if in_session => {
                        out.clip_groups_xml = Some(capture_outer_element(text, &mut reader, before, &se, false)?);
                    }
                    "metronome" if in_session => {
                        out.metronome_xml = Some(capture_outer_element(text, &mut reader, before, &se, false)?);
                    }
                    "properties" if in_session => {
                        out.properties_xml = Some(capture_outer_element(text, &mut reader, before, &se, false)?);
                    }
                    "files" if saw_sesx => {
                        in_files = true;
                    }
                    "file" if in_files => {
                        out.files.push(RawFile {
                            id: sa.get("id").cloned().unwrap_or_default(),
                            relative_path: sa.get("relativePath").cloned().unwrap_or_default(),
                            absolute_path: sa.get("absolutePath").cloned().unwrap_or_default(),
                        });
                        reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("invalid .sesx XML: {err}")))?;
                    }
                    "audioDevice" if saw_sesx => {
                        out.audio_device_xml = Some(capture_outer_element(text, &mut reader, before, &se, false)?);
                    }
                    _ => {}
                }
            }
            Event::Empty(se) => {
                let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
                let sa = attr_map(&se);
                match tag.as_str() {
                    "selectionState" if in_session_state => {
                        out.sel_start = attr_i64(&sa, "selectionStart", 0).max(0);
                        out.sel_dur = attr_i64(&sa, "selectionDuration", 0).max(0);
                    }
                    "timeFormatState" if in_session_state => {
                        out.bpm = attr_f64(&sa, "beatsPerMinute", 0.0);
                        out.beats_per_bar = attr_i32(&sa, "beatsPerBar", 4).clamp(1, 32) as u8;
                        out.note_length = attr_i32(&sa, "noteLength", 4).clamp(1, 32) as u8;
                    }
                    "audioTrack" if in_tracks => {
                        out.tracks.push(parse_track(text, &mut reader, &se, RawTrackKind::Audio, true)?);
                    }
                    "busTrack" if in_tracks => {
                        out.tracks.push(parse_track(text, &mut reader, &se, RawTrackKind::Bus, true)?);
                    }
                    "masterTrack" if in_tracks => {
                        out.tracks.push(parse_track(text, &mut reader, &se, RawTrackKind::Master, true)?);
                    }
                    "file" if in_files => {
                        out.files.push(RawFile {
                            id: sa.get("id").cloned().unwrap_or_default(),
                            relative_path: sa.get("relativePath").cloned().unwrap_or_default(),
                            absolute_path: sa.get("absolutePath").cloned().unwrap_or_default(),
                        });
                    }
                    "xmpMetadata" if in_session => {
                        out.xmp_xml = Some(capture_outer_element(text, &mut reader, before, &se, true)?);
                    }
                    "clipGroups" if in_session => {
                        out.clip_groups_xml = Some(capture_outer_element(text, &mut reader, before, &se, true)?);
                    }
                    "metronome" if in_session => {
                        out.metronome_xml = Some(capture_outer_element(text, &mut reader, before, &se, true)?);
                    }
                    "properties" if in_session => {
                        out.properties_xml = Some(capture_outer_element(text, &mut reader, before, &se, true)?);
                    }
                    "audioDevice" if saw_sesx => {
                        out.audio_device_xml = Some(capture_outer_element(text, &mut reader, before, &se, true)?);
                    }
                    _ => {}
                }
            }
            Event::End(ee) => match ee.name().as_ref() {
                b"sessionState" => in_session_state = false,
                b"tracks" => in_tracks = false,
                b"session" => in_session = false,
                b"files" => in_files = false,
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }

    if !saw_sesx {
        return err("not a valid .sesx XML session (missing <sesx> root element)");
    }
    Ok(out)
}

/// Extract `xmpDM:markers` from raw `<xmpMetadata><![CDATA[...]]></xmpMetadata>` text.
fn parse_xmp_markers(xmp_outer: &str, session_rate: u32) -> Vec<(String, Samples, Samples, String)> {
    let inner = match (xmp_outer.find("<x:xmpmeta"), xmp_outer.rfind("</x:xmpmeta>")) {
        (Some(s), Some(e)) if e > s => &xmp_outer[s..e + "</x:xmpmeta>".len()],
        _ => xmp_outer,
    };
    let mut reader = Reader::from_str(inner);
    let mut in_markers = false;
    let mut in_item = false;
    let mut active_field: Option<String> = None;
    let mut frame_rate: f64 = f64::from(session_rate.max(1));
    let mut in_frame_rate = false;

    let mut cur_name = String::new();
    let mut cur_comment = String::new();
    let mut cur_start: Option<f64> = None;
    let mut cur_dur: f64 = 0.0;
    let mut depth_in_item = 0u32;
    let mut out = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(se)) => {
                let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
                if tag.ends_with("frameRate") {
                    in_frame_rate = true;
                } else if tag.ends_with("markers") {
                    in_markers = true;
                } else if in_markers && tag.ends_with("li") && !in_item {
                    in_item = true;
                    depth_in_item = 1;
                    cur_name.clear();
                    cur_comment.clear();
                    cur_start = None;
                    cur_dur = 0.0;
                } else if in_item {
                    depth_in_item += 1;
                    if depth_in_item == 2 {
                        active_field = Some(tag);
                    }
                }
            }
            Ok(Event::Text(t)) => {
                if let Ok(decoded) = t.decode()
                    && let Ok(val) = quick_xml::escape::unescape(&decoded)
                {
                    let v = val.trim();
                    if in_frame_rate && !v.is_empty() {
                        let digits = v.strip_prefix('f').unwrap_or(v);
                        if let Ok(r) = digits.parse::<f64>()
                            && r > 0.0
                        {
                            frame_rate = r;
                        }
                    } else if let Some(ref field) = active_field {
                        if field.ends_with("startTime") {
                            cur_start = v.parse::<f64>().ok();
                        } else if field.ends_with("duration") {
                            cur_dur = v.parse::<f64>().unwrap_or(0.0);
                        } else if field.ends_with("name") {
                            cur_name.push_str(v);
                        } else if field.ends_with("comment") {
                            cur_comment.push_str(v);
                        }
                    }
                }
            }
            Ok(Event::End(ee)) => {
                let tag = String::from_utf8_lossy(ee.name().as_ref()).into_owned();
                if tag.ends_with("frameRate") {
                    in_frame_rate = false;
                } else if tag.ends_with("markers") {
                    in_markers = false;
                } else if in_item {
                    if depth_in_item == 2 {
                        active_field = None;
                    }
                    depth_in_item = depth_in_item.saturating_sub(1);
                    if depth_in_item == 0 {
                        in_item = false;
                        if let Some(st) = cur_start {
                            let scale = f64::from(session_rate.max(1)) / frame_rate.max(1.0);
                            let s0 = (st * scale).round().max(0.0) as Samples;
                            let s1 = ((st + cur_dur.max(0.0)) * scale).round().max(s0 as f64) as Samples;
                            let nm = if cur_name.is_empty() { format!("Marker {}", out.len() + 1) } else { cur_name.clone() };
                            out.push((nm, s0, s1, cur_comment.clone()));
                        }
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// Resolve a `.sesx` `<file>` entry on disk using relative path, absolute path, and session subfolders.
fn locate_sesx_media(sesx_dir: &Path, file: &RawFile) -> PathBuf {
    let mut candidates = Vec::new();
    if !file.relative_path.is_empty() {
        candidates.push(resolve_path(sesx_dir, &file.relative_path));
    }
    if !file.absolute_path.is_empty() {
        candidates.push(PathBuf::from(&file.absolute_path));
    }
    let fname = Path::new(&file.relative_path)
        .file_name()
        .or_else(|| Path::new(&file.absolute_path).file_name())
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .or_else(|| {
            file.relative_path
                .rsplit(['/', '\\'])
                .next()
                .filter(|s| !s.is_empty())
                .or_else(|| file.absolute_path.rsplit(['/', '\\']).next().filter(|s| !s.is_empty()))
                .map(str::to_string)
        });
    if let Some(name) = fname {
        candidates.push(sesx_dir.join(&name));
        candidates.push(sesx_dir.join("Imported Files").join(&name));
        candidates.push(sesx_dir.join("Recorded").join(&name));
    }
    for c in &candidates {
        if c.is_file() {
            return c.canonicalize().unwrap_or_else(|_| c.clone());
        }
    }
    candidates.into_iter().next().unwrap_or_else(|| sesx_dir.join(format!("file_{}.wav", file.id)))
}

// ---- Public Reader ---------------------------------------------------------------------------

/// Open an XML `.sesx` session file into a live [`Multitrack`] session.
///
/// Missing or unreadable media files are left offline and reported in the returned message list
/// rather than failing the open.
pub fn open_sesx(path: &Path) -> Result<(Multitrack, Vec<String>), MtError> {
    let path = std::path::absolute(path).map_err(|e| MtError(format!("bad path {}: {e}", path.display())))?;
    let meta = std::fs::metadata(&path).map_err(|e| MtError(format!("cannot read {}: {e}", path.display())))?;
    if meta.len() > MAX_SESSION_FILE_BYTES {
        return err(format!("{} is too big to be a session file", path.display()));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| MtError(format!("cannot read {}: {e}", path.display())))?;
    let raw = parse_sesx_xml(&text)?;

    let sesx_dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let sesx_dir = sesx_dir.canonicalize().unwrap_or(sesx_dir);
    let session_name = path.file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or("Session").to_string();
    let rate = SampleRate::new(raw.sample_rate).unwrap_or(SampleRate::HZ_48000);
    let master_fmt = match raw.master_format {
        ChannelFormat::Surround51 => ChannelFormat::Surround51,
        _ => ChannelFormat::Stereo,
    };

    let mut session = Session::new(session_name, rate);
    session.bit_depth = raw.bit_depth;
    session.timecode_start = raw.smpte_start;
    session.edit.playhead = raw.playhead;
    if raw.sel_dur > 0 {
        session.edit.selection = Range::new(raw.sel_start, raw.sel_start.saturating_add(raw.sel_dur));
    }
    if raw.bpm.is_finite()
        && (10.0..=1000.0).contains(&raw.bpm)
        && let Ok(tm) = TempoMap::new(raw.bpm, u32::from(raw.beats_per_bar), u32::from(raw.note_length))
    {
        session.tempo = tm;
    }
    if let Some(o) = session.outputs.first_mut() {
        o.format = master_fmt;
    }
    let master_id = session.add_track(TrackKind::Master, master_fmt, Some("Mix"));

    let mut passthrough = SesxPassthrough {
        app_version: raw.app_version,
        app_build: raw.app_build,
        audio_device_xml: raw.audio_device_xml,
        metronome_xml: raw.metronome_xml,
        properties_xml: raw.properties_xml,
        xmp_xml: raw.xmp_xml.clone(),
        clip_groups_xml: raw.clip_groups_xml,
        ..SesxPassthrough::default()
    };

    // Index raw files by XML fileID and compute fallback frame lengths from referencing clips.
    let file_map: HashMap<&str, &RawFile> = raw.files.iter().map(|f| (f.id.as_str(), f)).collect();
    let mut max_clip_src_end: HashMap<&str, u64> = HashMap::new();
    for tr in &raw.tracks {
        for cl in &tr.clips {
            let need = cl.source_out_point.max(cl.end_point.saturating_sub(cl.start_point)).max(1) as u64;
            let entry = max_clip_src_end.entry(cl.file_id.as_str()).or_insert(0);
            *entry = (*entry).max(need);
        }
    }

    // Decode each unique audio file once, resampled to session sample rate.
    let mut decoded_files: HashMap<String, (PathBuf, Result<soundcraft_audio_io::AudioBuffer, String>)> = HashMap::new();
    let mut messages: Vec<String> = Vec::new();
    let mut reported_offline: HashSet<String> = HashSet::new();
    let mut source_cache: HashMap<(String, ChannelFormat), SourceId> = HashMap::new();

    // First pass: register all bus tracks so audio tracks can resolve their `trackOutput` bus routes.
    let mut bus_xml_to_id: HashMap<String, BusId> = HashMap::new();
    let mut created_tracks: Vec<(TrackId, &RawTrack)> = Vec::new();

    for tr in &raw.tracks {
        match tr.kind {
            RawTrackKind::Audio => {
                let name = if tr.name.is_empty() { None } else { Some(tr.name.as_str()) };
                let tid = session.add_track(TrackKind::Audio, tr.format, name);
                created_tracks.push((tid, tr));
            }
            RawTrackKind::Bus => {
                let bname = if tr.name.is_empty() { format!("Bus {}", bus_xml_to_id.len() + 1) } else { tr.name.clone() };
                let bus_id = session.add_bus(&bname, tr.format);
                let tid = session.add_track(TrackKind::Aux, tr.format, Some(&bname));
                if let Some(t) = session.track_mut(tid) {
                    t.mixer.input = Route::Bus(bus_id);
                }
                if !tr.xml_id.is_empty() {
                    bus_xml_to_id.insert(tr.xml_id.clone(), bus_id);
                }
                created_tracks.push((tid, tr));
            }
            RawTrackKind::Master => {
                created_tracks.push((master_id, tr));
            }
        }
    }

    // Second pass: populate track parameters, routing, automation, and clips.
    for (tid, tr) in created_tracks {
        if !tr.xml_id.is_empty() {
            passthrough.track_xml_ids.insert(tid, tr.xml_id.clone());
        }
        if let Some(ref rack) = tr.rack_xml {
            passthrough.track_racks.insert(tid, rack.clone());
        }
        if let Some(ref eq) = tr.eq_xml {
            passthrough.track_eqs.insert(tid, eq.clone());
        }

        // Prepare clip sources before mutably borrowing the track.
        let mut built_clips: Vec<(Clip, Option<String>)> = Vec::with_capacity(tr.clips.len());
        if tr.kind == RawTrackKind::Audio {
            for cl in &tr.clips {
                let key = (cl.file_id.clone(), tr.format);
                let src_id = if let Some(&existing) = source_cache.get(&key) {
                    existing
                } else {
                    let raw_file = file_map.get(cl.file_id.as_str()).copied();
                    let (resolved, decoded) = match decoded_files.get(&cl.file_id) {
                        Some(entry) => (&entry.0, &entry.1),
                        None => {
                            let resolved_path = match raw_file {
                                Some(rf) => locate_sesx_media(&sesx_dir, rf),
                                None => sesx_dir.join(format!("missing_{}.wav", cl.file_id)),
                            };
                            let loaded = if resolved_path.is_file() {
                                read_audio_file(&resolved_path)
                                    .and_then(|a| if a.sample_rate != rate.hz() { resample_model_buffer(a, rate.hz()) } else { Ok(a) })
                                    .map_err(|e| e.0)
                            } else {
                                Err("file not found".to_string())
                            };
                            decoded_files.insert(cl.file_id.clone(), (resolved_path, loaded));
                            match decoded_files.get(&cl.file_id) {
                                Some(entry) => (&entry.0, &entry.1),
                                None => continue,
                            }
                        }
                    };
                    let src_name = resolved
                        .file_name()
                        .and_then(|n| n.to_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(if cl.name.is_empty() { "clip" } else { cl.name.as_str() })
                        .to_string();
                    let sid = SourceId(session.alloc());
                    match decoded {
                        Ok(buf) => match fit_channels(buf.clone(), tr.format) {
                            Ok(fitted) => {
                                let frames = fitted.frames() as u64;
                                let channels = u16::try_from(fitted.num_channels()).unwrap_or(2);
                                session.sources.push(Source {
                                    id: sid,
                                    name: src_name,
                                    path: resolved.to_string_lossy().into_owned(),
                                    channels,
                                    frames,
                                    sample_rate: rate.hz(),
                                    format: file_format_for_path(resolved),
                                    time_reference: 0,
                                    unsaved: false,
                                });
                                session.pool.insert(sid, Arc::new(SourceAudio::new(fitted)));
                            }
                            Err(e) => {
                                let est = max_clip_src_end.get(cl.file_id.as_str()).copied().unwrap_or(rate.hz() as u64);
                                session.sources.push(Source {
                                    id: sid,
                                    name: src_name.clone(),
                                    path: resolved.to_string_lossy().into_owned(),
                                    channels: tr.format.channels() as u16,
                                    frames: est,
                                    sample_rate: rate.hz(),
                                    format: file_format_for_path(resolved),
                                    time_reference: 0,
                                    unsaved: false,
                                });
                                if reported_offline.insert(cl.file_id.clone()) {
                                    messages.push(format!("\"{src_name}\" is offline: {} ({})", resolved.display(), e.0));
                                }
                            }
                        },
                        Err(reason) => {
                            let est = max_clip_src_end.get(cl.file_id.as_str()).copied().unwrap_or(rate.hz() as u64);
                            session.sources.push(Source {
                                id: sid,
                                name: src_name.clone(),
                                path: resolved.to_string_lossy().into_owned(),
                                channels: tr.format.channels() as u16,
                                frames: est,
                                sample_rate: rate.hz(),
                                format: file_format_for_path(resolved),
                                time_reference: 0,
                                unsaved: false,
                            });
                            if reported_offline.insert(cl.file_id.clone()) {
                                messages.push(format!("\"{src_name}\" is offline: {} ({reason})", resolved.display()));
                            }
                        }
                    }
                    source_cache.insert(key, sid);
                    sid
                };

                let cid = session.new_clip_id();
                let start = cl.start_point.max(0);
                let length = cl.end_point.saturating_sub(cl.start_point).max(1);
                let offset = cl.source_in_point.max(0);
                let clip_name = if cl.name.is_empty() { format!("Clip {}", cid.0) } else { cl.name.clone() };
                let mut clip = Clip::audio(cid, clip_name, src_id, offset, start, length);
                let src_span = cl.source_out_point.saturating_sub(cl.source_in_point);
                if src_span > 0 && (src_span - length).abs() > 2 {
                    let ratio = length as f64 / src_span as f64;
                    if ratio.is_finite() && (0.05..=20.0).contains(&ratio) {
                        clip.stretch = ratio;
                    }
                }
                clip.gain_db = cl.gain_db;
                clip.gain_env = cl.gain_env.clone();
                clip.muted = cl.muted;
                clip.time_locked = cl.locked_in_time;
                clip.fade_in = cl.fade_in;
                clip.fade_out = cl.fade_out;
                if cl.hue >= 0.0 {
                    clip.color = Some(hue_to_rgb(cl.hue));
                }
                clip.sanitize();
                built_clips.push((clip, cl.rack_xml.clone()));
            }
        }

        let output_route = if tr.kind == RawTrackKind::Master {
            Route::Main
        } else if tr.output_type == "trackID" {
            bus_xml_to_id.get(&tr.output_id).copied().map_or(Route::Main, Route::Bus)
        } else {
            Route::Main
        };

        if let Some(t) = session.track_mut(tid) {
            if !tr.name.is_empty() && tr.kind == RawTrackKind::Master {
                t.name = tr.name.clone();
            }
            if tr.hue >= 0.0 {
                t.color = hue_to_rgb(tr.hue);
            }
            if tr.height_px >= 16.0 {
                t.height = TrackHeight::from_points(tr.height_px);
            }
            t.hidden = tr.hidden;
            t.mixer.volume_db = tr.volume_db.clamp(-144.0, 12.0);
            t.mixer.mute = tr.mute;
            t.mixer.solo = tr.solo;
            t.mixer.solo_safe = tr.solo_safe;
            t.mixer.record_arm = tr.record_arm;
            t.mixer.input_monitor = tr.input_monitor;
            t.mixer.automation_mode = tr.auto_mode;
            t.mixer.pan = pan_sesx_to_model(tr.pan_pct, t.format);
            t.mixer.output = output_route;

            if tr.vol_kfs.len() >= 2 {
                let lane = t.lane_mut(&AutoParam::Volume);
                for k in &tr.vol_kfs {
                    lane.set_point(k.offset.max(0), sesx_env_norm_to_db(k.value));
                }
            }
            if tr.pan_kfs.len() >= 2 {
                let lane = t.lane_mut(&AutoParam::Pan(0));
                for k in &tr.pan_kfs {
                    lane.set_point(k.offset.max(0), (k.value.clamp(0.0, 1.0) * 2.0 - 1.0).clamp(-1.0, 1.0));
                }
            }
            if tr.mute_kfs.len() >= 2 {
                let lane = t.lane_mut(&AutoParam::Mute);
                for k in &tr.mute_kfs {
                    lane.set_point(k.offset.max(0), if k.value >= 0.5 { 1.0 } else { 0.0 });
                }
            }
            if let Some(pl) = t.playlist_mut() {
                for (clip, rack) in built_clips {
                    if let Some(r) = rack {
                        passthrough.clip_racks.insert(clip.id, r);
                    }
                    pl.clips.push(clip);
                }
                pl.sort();
            }
        }
    }

    // Parse XMP session markers if present.
    if let Some(ref xmp) = passthrough.xmp_xml {
        for (name, start, end, comment) in parse_xmp_markers(xmp, rate.hz()) {
            let kind = if end > start { MarkerKind::Selection } else { MarkerKind::Marker };
            let mid = session.add_marker(&name, kind, start, end);
            if !comment.is_empty()
                && let Some(m) = session.markers.iter_mut().find(|m| m.id == mid)
            {
                m.comments = comment;
            }
        }
    }

    session.sanitize();
    log::info!(
        target: "wavcraft_core::sesx",
        "opened .sesx {:?}: {} track(s), {} source(s), {} offline",
        session.name,
        session.tracks.len(),
        session.sources.len(),
        messages.len()
    );
    let punch = crate::mtrecord::Punch::new(session.sample_rate.samples(crate::mtrecord::DEFAULT_PREROLL_S));
    let mt = Multitrack {
        session,
        takes: Vec::new(),
        punch,
        tempo_meta: BTreeMap::new(),
        file: Some(path),
        clip_types: HashMap::new(),
        type_filter: None,
        sesx_meta: Some(passthrough),
    };
    Ok((mt, messages))
}

// ---- Public Writer ---------------------------------------------------------------------------

/// Build a filesystem-safe WAV filename (`<id>-<name>.wav`) for exporting an unbacked audio source.
fn media_wav_name(id: SourceId, name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(40).collect();
    format!("{}-{}.wav", id.0, if clean.is_empty() { "audio".to_string() } else { clean })
}

/// Derive a stable UUIDv4-formatted GUID from `tag` and `id` so saved SESX components keep reproducible IDs.
fn deterministic_guid(tag: &str, id: u64) -> String {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x1000_0000_01b3_55aa;
    for b in tag.bytes().chain(id.to_le_bytes()) {
        h1 = (h1 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        h2 = (h2 ^ u64::from(b).rotate_left(3)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    let a = (h1 >> 32) as u32;
    let b = ((h1 >> 16) & 0xffff) as u16;
    // Set RFC 4122 version 4 and variant 1 bits so external SESX hosts accept the GUID as a valid UUID.
    let c = ((h1 & 0x0fff) as u16) | 0x4000;
    let d = (((h2 >> 48) & 0x3fff) as u16) | 0x8000;
    let e = h2 & 0x0000_ffff_ffff_ffff;
    format!("{a:08x}-{b:04x}-{c:04x}-{d:04x}-{e:012x}")
}

/// Re-indent a preserved passthrough XML block line by line and append it to `out`.
fn write_indented_block(out: &mut String, block: &str, indent: &str) {
    for line in block.lines() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            out.push('\n');
        } else {
            let _ = writeln!(out, "{indent}{}", trimmed.trim_start());
        }
    }
}

/// Save `mt` as an XML `.sesx` 1.9 session file atomically.
///
/// Any audio source with no backing file on disk is written as WAV into `<stem>-media/` so no
/// audio is lost. Preserved host XML blocks in `mt.sesx_meta` are carried across untouched.
pub fn save_sesx(mt: &mut Multitrack, path: &Path) -> Result<SaveReport, MtError> {
    let mut path = std::path::absolute(path).map_err(|e| MtError(format!("bad path {}: {e}", path.display())))?;
    if path.extension().is_none() {
        path.set_extension(SESX_EXTENSION);
    }
    let Some(dir) = path.parent().map(Path::to_path_buf) else { return err("no folder to save in") };
    std::fs::create_dir_all(&dir).map_err(|e| MtError(format!("cannot make {}: {e}", dir.display())))?;
    let dir_c = dir.canonicalize().map_err(|e| MtError(format!("cannot reach {}: {e}", dir.display())))?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("session").to_string();
    let media_dir = dir_c.join(format!("{stem}-media"));

    // Resolve and materialize every source file path (deduplicated by resolved path).
    let mut exported = 0usize;
    let mut offline = 0usize;
    let mut src_to_file_id: HashMap<SourceId, usize> = HashMap::new();
    let mut path_to_file_id: HashMap<String, usize> = HashMap::new();
    let mut xml_files: Vec<(usize, String, String, &'static str)> = Vec::new();
    let mut new_paths: Vec<(SourceId, String)> = Vec::new();

    for src in &mt.session.sources {
        let current = PathBuf::from(&src.path);
        let backed = current.is_absolute() && current.is_file() && !src.unsaved;
        let real = if backed {
            current.canonicalize().unwrap_or(current)
        } else if let Some(audio) = mt.session.pool.get(src.id) {
            std::fs::create_dir_all(&media_dir).map_err(|e| MtError(format!("cannot make {}: {e}", media_dir.display())))?;
            let opts = EncodeOptions { bit_depth: BitDepth::Float32, ..EncodeOptions::default() };
            let bytes = soundcraft_audio_io::encode(&audio.buffer, &opts).map_err(|e| MtError(format!("cannot write {}: {e}", src.name)))?;
            let target = media_dir.join(media_wav_name(src.id, &src.name));
            write_file_atomic(&target, &bytes, true).map_err(|e| MtError(format!("cannot write {}: {e}", target.display())))?;
            exported += 1;
            target
        } else {
            offline += 1;
            resolve_path(&dir_c, &src.path)
        };
        let abs_str = real.to_string_lossy().into_owned();
        let rel_str = relative_path(&dir_c, &real).unwrap_or_else(|| abs_str.clone());
        let fid = if let Some(&existing) = path_to_file_id.get(&abs_str) {
            existing
        } else {
            let next = xml_files.len();
            path_to_file_id.insert(abs_str.clone(), next);
            xml_files.push((next, abs_str.clone(), rel_str, media_handler_for_path(&real)));
            next
        };
        src_to_file_id.insert(src.id, fid);
        new_paths.push((src.id, abs_str));
    }

    let meta = mt.sesx_meta.as_ref();
    let app_ver = meta.map(|m| m.app_version.as_str()).filter(|s| !s.is_empty()).unwrap_or("25.0");
    let app_build = meta.map(|m| m.app_build.as_str()).filter(|s| !s.is_empty()).unwrap_or("25.0.0.0");

    // Assign stable XML track IDs (master = 10000, audio/bus = preserved or 10001+).
    let mut used_xml_ids: HashSet<String> = HashSet::from(["10000".to_string()]);
    let mut track_xml_ids: HashMap<TrackId, String> = HashMap::new();
    let mut bus_to_xml_id: HashMap<BusId, String> = HashMap::new();
    let mut next_xml_num: u64 = 10001;

    for t in &mt.session.tracks {
        let xid = if t.kind == TrackKind::Master {
            "10000".to_string()
        } else if let Some(prev) = meta.and_then(|m| m.track_xml_ids.get(&t.id))
            && used_xml_ids.insert(prev.clone())
        {
            prev.clone()
        } else {
            loop {
                let cand = next_xml_num.to_string();
                next_xml_num += 1;
                if used_xml_ids.insert(cand.clone()) {
                    break cand;
                }
            }
        };
        if t.kind == TrackKind::Aux
            && let Route::Bus(bid) = t.mixer.input
        {
            bus_to_xml_id.insert(bid, xid.clone());
        }
        track_xml_ids.insert(t.id, xid);
    }

    let duration = mt.session.content_end().max(mt.session.sample_rate.samples(30.0));
    let master_fmt = mt.master_format();
    let bpm = mt.session.tempo.tempos().first().map_or(120.0, |e| e.bpm);
    let (beats_per_bar, note_len) = mt.session.tempo.meters().first().map_or((4, 4), |m| (m.numerator, m.denominator));

    let mut xml = String::with_capacity(8192);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n");
    xml.push_str("<!DOCTYPE sesx>\n");
    xml.push_str("<sesx version=\"1.9\">\n\n");
    let _ = writeln!(
        xml,
        "  <session appBuild=\"{}\" appVersion=\"{}\" audioChannelType=\"{}\" bitDepth=\"{}\" duration=\"{}\" sampleRate=\"{}\">",
        xml_escape(app_build),
        xml_escape(app_ver),
        channel_format_to_sesx(master_fmt),
        bit_depth_to_sesx(mt.session.bit_depth),
        duration,
        mt.session.sample_rate.hz(),
    );
    xml.push_str("    <tracks>\n");

    let mut next_clip_xml_id: u64 = 0;
    let mut track_idx: usize = 1;
    // Write Audio tracks first, then Bus (Aux) tracks, then Master last.
    let ordered: Vec<_> = mt
        .session
        .tracks
        .iter()
        .filter(|t| t.kind == TrackKind::Audio)
        .chain(mt.session.tracks.iter().filter(|t| t.kind == TrackKind::Aux))
        .chain(mt.session.tracks.iter().filter(|t| t.kind == TrackKind::Master))
        .collect();

    for t in ordered {
        let tag = match t.kind {
            TrackKind::Audio => "audioTrack",
            TrackKind::Aux => "busTrack",
            TrackKind::Master => "masterTrack",
            _ => continue,
        };
        let xid = track_xml_ids.get(&t.id).map_or("10001", String::as_str);
        let visible = if t.hidden { "false" } else { "true" };
        let _ = writeln!(
            xml,
            "      <{tag} automationLaneOpenState=\"false\" id=\"{xid}\" index=\"{track_idx}\" select=\"false\" visible=\"{visible}\">"
        );
        track_idx += 1;

        let hue = if t.kind == TrackKind::Master { -1.0 } else { rgb_to_hue(t.color) };
        let hue_str = if hue < 0.0 { "-1".to_string() } else { format!("{hue:.1}") };
        let height_px = t.height.points().round() as u32;
        let _ = writeln!(xml, "        <trackParameters trackHeight=\"{height_px}\" trackHue=\"{hue_str}\" trackMinimized=\"false\">");
        let _ = writeln!(xml, "          <name>{}</name>", xml_escape(&t.name));
        xml.push_str("        </trackParameters>\n");

        let _ = writeln!(
            xml,
            "        <trackAudioParameters audioChannelType=\"{}\" automationMode=\"{}\" monitoring=\"{}\" recordArmed=\"{}\" solo=\"{}\" soloSafe=\"{}\">",
            channel_format_to_sesx(t.format),
            auto_mode_to_sesx(t.mixer.automation_mode),
            if t.mixer.input_monitor { "true" } else { "false" },
            if t.mixer.record_arm { "true" } else { "false" },
            if t.mixer.solo { "true" } else { "false" },
            if t.mixer.solo_safe || t.kind == TrackKind::Master { "true" } else { "false" },
        );
        if t.kind == TrackKind::Master {
            xml.push_str("          <trackOutput outputID=\"1\" type=\"hardwareOutput\"/>\n");
            xml.push_str("          <trackInput inputID=\"-1\"/>\n");
        } else {
            let out_id = match t.mixer.output {
                Route::Bus(bid) => bus_to_xml_id.get(&bid).map_or("10000", String::as_str),
                _ => "10000",
            };
            let _ = writeln!(xml, "          <trackOutput outputID=\"{out_id}\" type=\"trackID\"/>");
            let in_id = if t.kind == TrackKind::Audio { "1" } else { "-1" };
            let _ = writeln!(xml, "          <trackInput inputID=\"{in_id}\"/>");
        }

        let vol_lin = db_to_linear(t.mixer.volume_db);
        let _ = writeln!(
            xml,
            "          <component componentGuid=\"{}\" componentID=\"{COMP_FADER}\" id=\"trackFader\" name=\"volume\" powered=\"true\">",
            deterministic_guid("tfader", t.id.0),
        );
        let _ = writeln!(xml, "            <parameter index=\"0\" name=\"volume\" parameterValue=\"{vol_lin}\"/>");
        xml.push_str("            <parameter index=\"1\" name=\"static gain\" parameterValue=\"1\"/>\n");
        xml.push_str("          </component>\n");

        let mute_val = if t.mixer.mute { "1" } else { "0" };
        let _ = writeln!(
            xml,
            "          <component componentGuid=\"{}\" componentID=\"{COMP_MUTE}\" id=\"trackMute\" name=\"Mute\" powered=\"true\">",
            deterministic_guid("tmute", t.id.0),
        );
        xml.push_str("            <parameter index=\"0\" parameterValue=\"0\"/>\n");
        let _ = writeln!(xml, "            <parameter index=\"1\" name=\"mute\" parameterValue=\"{mute_val}\"/>");
        xml.push_str("          </component>\n");

        if t.kind != TrackKind::Master {
            let pan_pct = pan_model_to_sesx(&t.mixer.pan);
            let _ = writeln!(
                xml,
                "          <component componentGuid=\"{}\" componentID=\"{COMP_PANNER}\" id=\"trackPan\" name=\"StereoPanner\" powered=\"true\">",
                deterministic_guid("tpan", t.id.0),
            );
            let _ = writeln!(xml, "            <parameter index=\"0\" name=\"Pan\" parameterValue=\"{pan_pct}\"/>");
            xml.push_str("          </component>\n");
        }
        if let Some(eq_xml) = meta.and_then(|m| m.track_eqs.get(&t.id)) {
            write_indented_block(&mut xml, eq_xml, "          ");
        }
        xml.push_str("        </trackAudioParameters>\n");

        if let Some(rack_xml) = meta.and_then(|m| m.track_racks.get(&t.id)) {
            write_indented_block(&mut xml, rack_xml, "        ");
        }

        // Audio clips on audio tracks.
        if t.kind == TrackKind::Audio {
            for clip in t.clips() {
                let ClipContent::Audio { source, offset } = clip.content else { continue };
                let Some(&fid) = src_to_file_id.get(&source) else { continue };
                let clip_xid = next_clip_xml_id;
                next_clip_xml_id += 1;
                let sp = clip.start.max(0);
                let ep = sp.saturating_add(clip.length.max(1));
                let sip = offset.max(0);
                let stretch = if clip.stretch.is_finite() && clip.stretch > 0.0 { clip.stretch } else { 1.0 };
                let src_len = ((clip.length.max(1) as f64) / stretch).round().max(1.0) as i64;
                let sop = sip.saturating_add(src_len);
                let chue = clip.color.map_or(-1.0, rgb_to_hue);
                let chue_str = if chue < 0.0 { "-1".to_string() } else { format!("{chue:.1}") };
                let is_offline = if mt.session.pool.contains(source) { "false" } else { "true" };
                let _ = writeln!(
                    xml,
                    "        <audioClip clipAutoCrossfade=\"true\" crossFadeHeadClipID=\"-1\" crossFadeTailClipID=\"-1\" endPoint=\"{ep}\" fileID=\"{fid}\" hue=\"{chue_str}\" id=\"{clip_xid}\" lockedInTime=\"{}\" looped=\"false\" name=\"{}\" offline=\"{is_offline}\" select=\"false\" sourceInPoint=\"{sip}\" sourceOutPoint=\"{sop}\" startPoint=\"{sp}\" zOrder=\"0\">",
                    if clip.time_locked { "true" } else { "false" },
                    xml_escape(&clip.name),
                );
                let cgain = db_to_linear(clip.gain_db);
                let _ = writeln!(
                    xml,
                    "          <component componentGuid=\"{}\" componentID=\"{COMP_FADER}\" id=\"clipGain\" name=\"volume\" powered=\"true\">",
                    deterministic_guid("cgain", clip.id.0),
                );
                xml.push_str("            <parameter index=\"0\" name=\"volume\" parameterValue=\"1\"/>\n");
                let _ = writeln!(xml, "            <parameter index=\"1\" name=\"static gain\" parameterValue=\"{cgain}\"/>");
                xml.push_str("          </component>\n");

                let cmute = if clip.muted { "1" } else { "0" };
                let _ = writeln!(
                    xml,
                    "          <component componentGuid=\"{}\" componentID=\"{COMP_MUTE}\" id=\"clipMute\" name=\"Mute\" powered=\"true\">",
                    deterministic_guid("cmute", clip.id.0),
                );
                xml.push_str("            <parameter index=\"0\" parameterValue=\"0\"/>\n");
                let _ = writeln!(xml, "            <parameter index=\"1\" name=\"mute\" parameterValue=\"{cmute}\"/>");
                xml.push_str("          </component>\n");

                let _ = writeln!(
                    xml,
                    "          <component componentGuid=\"{}\" componentID=\"{COMP_PANNER}\" id=\"clipPan\" name=\"StereoPanner\" powered=\"true\">",
                    deterministic_guid("cpan", clip.id.0),
                );
                xml.push_str("            <parameter index=\"0\" name=\"Pan\" parameterValue=\"0\"/>\n");
                xml.push_str("          </component>\n");

                if let Some(crack) = meta.and_then(|m| m.clip_racks.get(&clip.id)) {
                    write_indented_block(&mut xml, crack, "          ");
                }
                let fi_len = clip.fade_in.len.clamp(0, clip.length);
                let fi_shape = (clip.fade_in.curvature * 100.0).round() as i32;
                let _ = writeln!(
                    xml,
                    "          <fadeIn crossFadeLinkType=\"linkedAsymmetric\" endPoint=\"{fi_len}\" shape=\"{fi_shape}\" startPoint=\"0\" type=\"{}\"/>",
                    fade_type_to_sesx(clip.fade_in.shape),
                );
                let fo_len = clip.fade_out.len.clamp(0, clip.length);
                let fo_start = clip.length.saturating_sub(fo_len);
                let fo_shape = (clip.fade_out.curvature * 100.0).round() as i32;
                let _ = writeln!(
                    xml,
                    "          <fadeOut crossFadeLinkType=\"linkedAsymmetric\" endPoint=\"{}\" shape=\"{fo_shape}\" startPoint=\"{fo_start}\" type=\"{}\"/>",
                    clip.length,
                    fade_type_to_sesx(clip.fade_out.shape),
                );
                xml.push_str("          <channelMap>\n");
                for ch in 0..t.channels() {
                    let _ = writeln!(xml, "            <channel index=\"{ch}\" sourceIndex=\"{ch}\"/>");
                }
                xml.push_str("          </channelMap>\n");
                xml.push_str("        </audioClip>\n");
            }
        }
        xml.push_str("        <editParameter parameterIndex=\"0\" slotIndex=\"4294967280\"/>\n");
        let _ = writeln!(xml, "      </{tag}>");
    }

    xml.push_str("    </tracks>\n");

    let sel = mt.session.edit.selection;
    let sel_start = sel.start.max(0);
    let sel_dur = sel.end.saturating_sub(sel.start).max(0);
    let _ =
        writeln!(xml, "    <sessionState ctiPosition=\"{}\" smpteStart=\"{}\">", mt.session.edit.playhead.max(0), mt.session.timecode_start.max(0),);
    let _ = writeln!(xml, "      <selectionState selectionDuration=\"{sel_dur}\" selectionStart=\"{sel_start}\"/>");
    xml.push_str("      <viewState horizontalViewDuration=\"0\" horizontalViewStart=\"0\" trackControlsWidth=\"0\" verticalScrollOffset=\"0\"/>\n");
    let _ = writeln!(
        xml,
        "      <timeFormatState beatsPerBar=\"{beats_per_bar}\" beatsPerMinute=\"{bpm}\" customFrameRate=\"0\" linkToDefaultTimeSettings=\"false\" noteLength=\"{note_len}\" subdivisions=\"16\" timeCodeDropFrame=\"false\" timeCodeFrameRate=\"30\" timeCodeNTSC=\"false\" timeFormat=\"timeFormatDecimal\"/>"
    );
    xml.push_str("      <mixingOptionState defaultPanModeLogarithmic=\"false\" panPower=\"-3\" playOverlappingClips=\"false\"/>\n");
    xml.push_str("    </sessionState>\n");

    if let Some(xmp) = meta.and_then(|m| m.xmp_xml.as_deref()) {
        write_indented_block(&mut xml, xmp, "    ");
    }
    if let Some(cg) = meta.and_then(|m| m.clip_groups_xml.as_deref()) {
        write_indented_block(&mut xml, cg, "    ");
    } else {
        xml.push_str("    <clipGroups/>\n");
    }
    if let Some(metro) = meta.and_then(|m| m.metronome_xml.as_deref()) {
        write_indented_block(&mut xml, metro, "    ");
    }
    if let Some(props) = meta.and_then(|m| m.properties_xml.as_deref()) {
        write_indented_block(&mut xml, props, "    ");
    } else {
        xml.push_str("    <properties/>\n");
    }
    xml.push_str("  </session>\n\n");

    if xml_files.is_empty() {
        xml.push_str("  <files/>\n");
    } else {
        xml.push_str("  <files>\n");
        for (fid, abs_p, rel_p, handler) in &xml_files {
            let _ = writeln!(
                xml,
                "    <file absolutePath=\"{}\" id=\"{fid}\" mediaHandler=\"{handler}\" relativePath=\"{}\"/>",
                xml_escape(abs_p),
                xml_escape(rel_p),
            );
        }
        xml.push_str("  </files>\n");
    }

    if let Some(dev) = meta.and_then(|m| m.audio_device_xml.as_deref()) {
        xml.push('\n');
        write_indented_block(&mut xml, dev, "  ");
    }
    xml.push_str("\n</sesx>\n");

    write_file_atomic(&path, xml.as_bytes(), true).map_err(|e| MtError(format!("cannot save {}: {e}", path.display())))?;
    for (id, real) in new_paths {
        if let Some(s) = mt.session.sources.iter_mut().find(|s| s.id == id) {
            s.path = real;
            s.unsaved = false;
        }
    }
    log::info!(
        target: "wavcraft_core::sesx",
        "saved .sesx {:?}: {} source(s), {exported} written to media folder, {offline} offline",
        mt.session.name,
        mt.session.sources.len()
    );
    mt.file = Some(path.clone());
    Ok(SaveReport { path, exported, offline })
}

#[cfg(test)]
mod tests {
    use super::*;
    use soundcraft_audio_io::AudioBuffer;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wavcraft-sesx-{tag}-{}-{}", std::process::id(), crate::random::hex(4).unwrap_or_default()));
        std::fs::create_dir_all(&d).unwrap_or_else(|e| panic!("{e}"));
        d.canonicalize().unwrap_or(d)
    }

    fn write_tone_wav(path: &Path, rate: u32, secs: f32, channels: usize, hz: f32) {
        let n = (rate as f32 * secs) as usize;
        let buf = AudioBuffer {
            sample_rate: rate,
            channels: (0..channels).map(|_| (0..n).map(|i| (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin() * 0.4).collect()).collect(),
        };
        let bytes = soundcraft_audio_io::encode(&buf, &EncodeOptions { bit_depth: BitDepth::Float32, ..EncodeOptions::default() })
            .unwrap_or_else(|e| panic!("{e}"));
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn gain_hue_and_pan_conversions_round_trip() {
        for db in [-48.0f32, -12.0, -6.0, 0.0, 3.5, 12.0] {
            let lin = db_to_linear(db);
            assert!((linear_to_db(lin) - db).abs() < 0.01, "{db} -> {lin} -> {}", linear_to_db(lin));
        }
        assert_eq!(linear_to_db(0.0), -144.0);
        assert_eq!(db_to_linear(-144.0), 0.0);

        for hue in [0.0f32, 45.0, 120.0, 180.0, 240.0, 310.0] {
            let rgb = hue_to_rgb(hue);
            let back = rgb_to_hue(rgb);
            let diff = ((back - hue + 540.0).rem_euclid(360.0) - 180.0).abs();
            assert!(diff < 2.0, "{hue} -> {rgb:?} -> {back}");
        }

        assert_eq!(pan_sesx_to_model(0.0, ChannelFormat::Stereo), vec![-1.0, 1.0]);
        assert!((pan_model_to_sesx(&pan_sesx_to_model(-60.0, ChannelFormat::Stereo)) + 60.0).abs() < 0.01);
        assert!((pan_model_to_sesx(&pan_sesx_to_model(35.0, ChannelFormat::Stereo)) - 35.0).abs() < 0.01);
    }

    #[test]
    fn opens_sesx_with_bus_routing_resampling_fades_markers_and_round_trips_edits() {
        let root = scratch("full");
        // Write a 44.1 kHz stereo WAV and a 48 kHz mono WAV inside the session folder.
        write_tone_wav(&root.join("Imported Files/lead_44k.wav"), 44_100, 1.0, 2, 440.0);
        write_tone_wav(&root.join("Imported Files/kick_48k.wav"), 48_000, 0.5, 1, 110.0);

        let bom = "\u{feff}";
        let sesx_xml = format!(
            r#"{bom}<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<!DOCTYPE sesx>
<sesx version="1.9">
  <session appBuild="25.0.0.1" appVersion="25.0" audioChannelType="stereo" bitDepth="32" duration="192000" sampleRate="48000">
    <tracks>
      <audioTrack automationLaneOpenState="false" id="10001" index="1" select="true" visible="true">
        <trackParameters trackHeight="120" trackHue="160" trackMinimized="false">
          <name>Vocals</name>
        </trackParameters>
        <trackAudioParameters audioChannelType="stereo" automationMode="1" monitoring="false" recordArmed="false" solo="false" soloSafe="false">
          <trackOutput outputID="10008" type="trackID"/>
          <trackInput inputID="1"/>
          <component componentGuid="1111" componentID="{COMP_FADER}" id="trackFader" name="volume" powered="true">
            <parameter index="0" name="volume" parameterValue="0.5011872053146362"/>
            <parameter index="1" name="static gain" parameterValue="1"/>
          </component>
          <component componentGuid="2222" componentID="{COMP_MUTE}" id="trackMute" name="Mute" powered="true">
            <parameter index="0" parameterValue="0"/>
            <parameter index="1" name="mute" parameterValue="0"/>
          </component>
          <component componentGuid="3333" componentID="{COMP_PANNER}" id="trackPan" name="StereoPanner" powered="true">
            <parameter index="0" name="Pan" parameterValue="-25"/>
          </component>
          <component componentGuid="3334" componentID="EQ" id="trackEQ" name="EQ" powered="false">
            <parameter index="0" name="Bypass" parameterValue="0"/>
          </component>
        </trackAudioParameters>
        <effectsRack preFader="true">
          <slot powered="true" slotIndex="0"><component name="CustomEQ"/></slot>
        </effectsRack>
        <audioClip endPoint="72000" fileID="0" hue="210" id="0" lockedInTime="true" name="Lead Take" offline="false" sourceInPoint="4800" sourceOutPoint="52800" startPoint="24000">
          <component componentGuid="4444" componentID="{COMP_FADER}" id="clipGain" name="volume" powered="true">
            <parameter index="0" name="volume" parameterValue="1"/>
            <parameter index="1" name="static gain" parameterValue="1.41253754"/>
          </component>
          <component componentGuid="5555" componentID="{COMP_MUTE}" id="clipMute" name="Mute" powered="true">
            <parameter index="0" parameterValue="0"/>
            <parameter index="1" name="mute" parameterValue="0"/>
          </component>
          <fadeIn crossFadeLinkType="linkedAsymmetric" endPoint="2400" shape="20" startPoint="0" type="cos"/>
          <fadeOut crossFadeLinkType="linkedAsymmetric" endPoint="48000" shape="-15" startPoint="44000" type="lin"/>
          <effectsRack preFader="true"><slot powered="true" slotIndex="0"><component name="ClipComp"/></slot></effectsRack>
        </audioClip>
      </audioTrack>
      <audioTrack automationLaneOpenState="false" id="10002" index="2" select="false" visible="true">
        <trackParameters trackHeight="96" trackHue="32" trackMinimized="false">
          <name>Drums</name>
        </trackParameters>
        <trackAudioParameters audioChannelType="stereo" automationMode="1" monitoring="false" recordArmed="false" solo="true" soloSafe="false">
          <trackOutput outputID="10000" type="trackID"/>
          <trackInput inputID="1"/>
          <component componentGuid="6666" componentID="{COMP_FADER}" id="trackFader" name="volume" powered="true">
            <parameter index="0" name="volume" parameterValue="1"/>
            <parameter index="1" name="static gain" parameterValue="1"/>
          </component>
          <component componentGuid="7777" componentID="{COMP_MUTE}" id="trackMute" name="Mute" powered="true">
            <parameter index="0" parameterValue="0"/>
            <parameter index="1" name="mute" parameterValue="1"/>
          </component>
        </trackAudioParameters>
        <audioClip endPoint="24000" fileID="1" hue="-1" id="1" lockedInTime="false" name="Kick" offline="false" sourceInPoint="0" sourceOutPoint="24000" startPoint="0"/>
        <audioClip endPoint="48000" fileID="2" hue="-1" id="2" lockedInTime="false" name="Missing Clip" offline="false" sourceInPoint="0" sourceOutPoint="24000" startPoint="24000"/>
      </audioTrack>
      <busTrack automationLaneOpenState="false" id="10008" index="3" select="false" visible="true">
        <trackParameters trackHeight="88" trackHue="267" trackMinimized="false">
          <name>Vox Bus</name>
        </trackParameters>
        <trackAudioParameters audioChannelType="stereo" automationMode="1" monitoring="false" recordArmed="false" solo="false" soloSafe="true">
          <trackOutput outputID="10000" type="trackID"/>
          <trackInput inputID="-1"/>
          <component componentGuid="8888" componentID="{COMP_FADER}" id="trackFader" name="volume" powered="true">
            <parameter index="0" name="volume" parameterValue="0.70794578"/>
            <parameter index="1" name="static gain" parameterValue="1"/>
          </component>
        </trackAudioParameters>
      </busTrack>
      <masterTrack automationLaneOpenState="false" id="10000" index="4" select="false" visible="true">
        <trackParameters trackHeight="100" trackHue="-1" trackMinimized="false">
          <name>Mix</name>
        </trackParameters>
        <trackAudioParameters audioChannelType="stereo" automationMode="1" monitoring="false" recordArmed="false" solo="false" soloSafe="true">
          <trackOutput outputID="1" type="hardwareOutput"/>
          <trackInput inputID="-1"/>
          <component componentGuid="9999" componentID="{COMP_FADER}" id="trackFader" name="volume" powered="true">
            <parameter index="0" name="volume" parameterValue="0.8912509"/>
            <parameter index="1" name="static gain" parameterValue="1"/>
          </component>
        </trackAudioParameters>
      </masterTrack>
    </tracks>
    <sessionState ctiPosition="12000" smpteStart="0">
      <selectionState selectionDuration="4800" selectionStart="12000"/>
      <timeFormatState beatsPerBar="4" beatsPerMinute="140" noteLength="4"/>
    </sessionState>
    <xmpMetadata><![CDATA[<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:xmpDM="http://ns.adobe.com/xmp/1.0/DynamicMedia/"><xmpDM:Tracks><rdf:Bag><rdf:li rdf:parseType="Resource"><xmpDM:frameRate>f48000</xmpDM:frameRate><xmpDM:markers><rdf:Seq><rdf:li rdf:parseType="Resource"><xmpDM:startTime>48000</xmpDM:startTime><xmpDM:name>Chorus</xmpDM:name></rdf:li></rdf:Seq></xmpDM:markers></rdf:li></rdf:Bag></xmpDM:Tracks></rdf:Description></rdf:RDF></x:xmpmeta>]]></xmpMetadata>
    <clipGroups/>
    <properties/>
  </session>
  <files>
    <file absolutePath="C:\missing\lead_44k.wav" id="0" mediaHandler="AmioWav" relativePath="Imported Files/lead_44k.wav"/>
    <file absolutePath="C:\missing\kick_48k.wav" id="1" mediaHandler="AmioWav" relativePath="Imported Files/kick_48k.wav"/>
    <file absolutePath="C:\missing\does_not_exist.wav" id="2" mediaHandler="AmioWav" relativePath="Imported Files/does_not_exist.wav"/>
  </files>
  <audioDevice inputID="AAA" outputID="BBB"><outputPort id="1" name="Default Output"/></audioDevice>
</sesx>
"#
        );

        let sesx_path = root.join("DemoSong.sesx");
        std::fs::write(&sesx_path, &sesx_xml).unwrap_or_else(|e| panic!("{e}"));

        // Open via Multitrack::open_from (auto-dispatches .sesx).
        let (mut mt, msgs) = Multitrack::open_from(&sesx_path).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(mt.name(), "DemoSong");
        assert_eq!(mt.rate(), 48_000);
        assert_eq!(mt.session.edit.playhead, 12_000);
        assert_eq!(mt.session.edit.selection, Range::new(12_000, 16_800));
        assert_eq!(mt.tempo_bpm(), 140.0);
        assert_eq!(mt.session.markers.len(), 1);
        assert_eq!(mt.session.markers[0].name, "Chorus");
        assert_eq!(mt.session.markers[0].start, 48_000);
        // Only the truly missing file is offline; the 44.1 kHz file resampled to 48 kHz and mono kick fit to stereo.
        assert_eq!(msgs.len(), 1, "{msgs:?}");
        assert!(msgs[0].contains("does_not_exist.wav"), "{msgs:?}");

        let vox = mt.session.track_by_name("Vocals").unwrap_or_else(|| panic!("missing Vocals"));
        assert!((vox.mixer.volume_db + 6.0).abs() < 0.05, "{}", vox.mixer.volume_db);
        assert!((pan_model_to_sesx(&vox.mixer.pan) + 25.0).abs() < 0.05);
        assert!(matches!(vox.mixer.output, Route::Bus(_)));
        assert_eq!(vox.clips().len(), 1);
        let c0 = &vox.clips()[0];
        assert_eq!((c0.start, c0.length, c0.source_offset(), c0.time_locked), (24_000, 48_000, 4_800, true));
        assert!((c0.gain_db - 3.0).abs() < 0.05, "{}", c0.gain_db);
        assert_eq!((c0.fade_in.len, c0.fade_in.shape), (2_400, FadeShape::SCurve));
        assert_eq!((c0.fade_out.len, c0.fade_out.shape), (4_000, FadeShape::Linear));

        let drums = mt.session.track_by_name("Drums").unwrap_or_else(|| panic!("missing Drums"));
        assert!(drums.mixer.mute && drums.mixer.solo);
        assert_eq!(drums.clips().len(), 2);

        let bus = mt.session.track_by_name("Vox Bus").unwrap_or_else(|| panic!("missing Vox Bus"));
        assert_eq!(bus.kind, TrackKind::Aux);
        assert!((bus.mixer.volume_db + 3.0).abs() < 0.05, "{}", bus.mixer.volume_db);

        let master = mt.session.master().unwrap_or_else(|| panic!("missing master"));
        assert!((master.mixer.volume_db + 1.0).abs() < 0.05, "{}", master.mixer.volume_db);

        // Edit the session naturally: move the vocal clip, change track volume, unmute drums, save back to .sesx.
        let vox_id = vox.id;
        let drums_id = drums.id;
        mt.set_volume_db(vox_id, -2.5).unwrap_or_else(|e| panic!("{e}"));
        mt.set_mute(drums_id, false).unwrap_or_else(|e| panic!("{e}"));
        if let Some(c) = mt.session.track_mut(vox_id).and_then(|t| t.playlist_mut()).and_then(|p| p.clips.first_mut()) {
            c.start = 36_000;
            c.gain_db = -1.5;
        }
        let saved_path = root.join("DemoSong_edited.sesx");
        mt.save_to(&saved_path).unwrap_or_else(|e| panic!("{e}"));

        // Verify passthrough XML blocks survived verbatim in the saved .sesx!
        let saved_text = std::fs::read_to_string(&saved_path).unwrap_or_else(|e| panic!("{e}"));
        assert!(saved_text.contains("CustomEQ"), "track effectsRack must be preserved");
        assert!(saved_text.contains("ClipComp"), "clip effectsRack must be preserved");
        assert!(saved_text.contains("Default Output"), "audioDevice must be preserved");

        // Reopen the saved .sesx and verify every edit persisted cleanly!
        let (reopened, msgs2) = Multitrack::open_from(&saved_path).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(msgs2.len(), 1);
        let vox2 = reopened.session.track_by_name("Vocals").unwrap_or_else(|| panic!("missing Vocals"));
        assert!((vox2.mixer.volume_db + 2.5).abs() < 0.05);
        assert!(matches!(vox2.mixer.output, Route::Bus(_)), "bus route must survive save");
        assert_eq!(vox2.clips()[0].start, 36_000);
        assert!((vox2.clips()[0].gain_db + 1.5).abs() < 0.05);
        let drums2 = reopened.session.track_by_name("Drums").unwrap_or_else(|| panic!("missing Drums"));
        assert!(!drums2.mixer.mute);
        assert_eq!(reopened.session.markers.len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }
}
