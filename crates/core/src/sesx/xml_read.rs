//! XML parsing and attribute helpers for SESX 1.9 sessions and embedded XMP markers.

use std::collections::HashMap;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use soundcraft_model::time::Samples;
use soundcraft_model::{AutomationMode, BitDepthSetting, ChannelFormat, Fade};

use super::convert::{auto_mode_from_sesx, bit_depth_from_sesx, channel_format_from_sesx, fade_from_sesx, linear_to_db, sesx_env_norm_to_db};
use super::err;
use crate::multitrack::MtError;

// ---- Intermediate parsed XML structures ------------------------------------------------------

#[derive(Default)]
pub(super) struct RawFile {
    pub(super) id: String,
    pub(super) relative_path: String,
    pub(super) absolute_path: String,
}

#[derive(Default)]
pub(super) struct RawKeyframe {
    pub(super) offset: i64,
    pub(super) value: f32,
}

#[derive(Default)]
struct RawComponent {
    id: String,
    params_by_name: HashMap<String, f64>,
    params_by_index: HashMap<u32, f64>,
    keyframes: HashMap<String, Vec<RawKeyframe>>,
}

#[derive(Default)]
pub(super) struct RawClip {
    pub(super) name: String,
    pub(super) file_id: String,
    pub(super) start_point: i64,
    pub(super) end_point: i64,
    pub(super) source_in_point: i64,
    pub(super) source_out_point: i64,
    pub(super) hue: f32,
    pub(super) locked_in_time: bool,
    pub(super) gain_db: f32,
    pub(super) gain_env: Vec<(Samples, f32)>,
    pub(super) muted: bool,
    pub(super) fade_in: Fade,
    pub(super) fade_out: Fade,
    pub(super) rack_xml: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RawTrackKind {
    Audio,
    Bus,
    Master,
}

pub(super) struct RawTrack {
    pub(super) kind: RawTrackKind,
    pub(super) xml_id: String,
    pub(super) name: String,
    pub(super) format: ChannelFormat,
    pub(super) hue: f32,
    pub(super) height_px: f32,
    pub(super) hidden: bool,
    pub(super) solo: bool,
    pub(super) solo_safe: bool,
    pub(super) record_arm: bool,
    pub(super) input_monitor: bool,
    pub(super) auto_mode: AutomationMode,
    pub(super) output_type: String,
    pub(super) output_id: String,
    pub(super) volume_db: f32,
    pub(super) mute: bool,
    pub(super) pan_pct: f32,
    pub(super) vol_kfs: Vec<RawKeyframe>,
    pub(super) pan_kfs: Vec<RawKeyframe>,
    pub(super) mute_kfs: Vec<RawKeyframe>,
    pub(super) clips: Vec<RawClip>,
    pub(super) rack_xml: Option<String>,
    pub(super) eq_xml: Option<String>,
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

pub(super) struct RawSesx {
    pub(super) app_version: String,
    pub(super) app_build: String,
    pub(super) sample_rate: u32,
    pub(super) bit_depth: BitDepthSetting,
    pub(super) master_format: ChannelFormat,
    pub(super) playhead: i64,
    pub(super) smpte_start: i64,
    pub(super) sel_start: i64,
    pub(super) sel_dur: i64,
    pub(super) bpm: f64,
    pub(super) beats_per_bar: u8,
    pub(super) note_length: u8,
    pub(super) tracks: Vec<RawTrack>,
    pub(super) files: Vec<RawFile>,
    pub(super) audio_device_xml: Option<String>,
    pub(super) metronome_xml: Option<String>,
    pub(super) properties_xml: Option<String>,
    pub(super) xmp_xml: Option<String>,
    pub(super) clip_groups_xml: Option<String>,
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
pub(super) fn parse_sesx_xml(text: &str) -> Result<RawSesx, MtError> {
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
/// Non-finite `frameRate` or `duration` values are ignored, and markers with non-finite `startTime` are skipped.
pub(super) fn parse_xmp_markers(xmp_outer: &str, session_rate: u32) -> Vec<(String, Samples, Samples, String)> {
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
                            && r.is_finite()
                            && r > 0.0
                        {
                            frame_rate = r;
                        }
                    } else if let Some(ref field) = active_field {
                        if field.ends_with("startTime") {
                            cur_start = v.parse::<f64>().ok().filter(|x| x.is_finite());
                        } else if field.ends_with("duration") {
                            cur_dur = v.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(0.0);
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
                        if let Some(st) = cur_start
                            && st.is_finite()
                        {
                            let dur = if cur_dur.is_finite() { cur_dur.max(0.0) } else { 0.0 };
                            let scale = f64::from(session_rate.max(1)) / frame_rate.max(1.0);
                            let s0 = (st * scale).round().max(0.0) as Samples;
                            let s1 = ((st + dur) * scale).round().max(s0 as f64) as Samples;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_xmp_markers_rejects_non_finite_values() {
        let xml = r#"<x:xmpmeta><rdf:RDF><rdf:Description>
            <xmpDM:frameRate>fNaN</xmpDM:frameRate>
            <xmpDM:markers><rdf:Seq>
                <rdf:li rdf:parseType="Resource">
                    <xmpDM:startTime>NaN</xmpDM:startTime>
                    <xmpDM:duration>100</xmpDM:duration>
                    <xmpDM:name>BadNaN</xmpDM:name>
                </rdf:li>
                <rdf:li rdf:parseType="Resource">
                    <xmpDM:startTime>inf</xmpDM:startTime>
                    <xmpDM:duration>100</xmpDM:duration>
                    <xmpDM:name>BadInf</xmpDM:name>
                </rdf:li>
                <rdf:li rdf:parseType="Resource">
                    <xmpDM:startTime>48000</xmpDM:startTime>
                    <xmpDM:duration>inf</xmpDM:duration>
                    <xmpDM:name>GoodStartBadDur</xmpDM:name>
                </rdf:li>
            </rdf:Seq></xmpDM:markers>
        </rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let markers = parse_xmp_markers(xml, 48_000);
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].0, "GoodStartBadDur");
        assert_eq!((markers[0].1, markers[0].2), (48_000, 48_000));
    }
}
