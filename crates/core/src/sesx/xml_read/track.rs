//! SESX track (`<audioTrack>`, `<busTrack>`, `<masterTrack>`) and `<audioClip>` XML parsers.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::attrs::{attr_bool, attr_f32, attr_i32, attr_i64, attr_map, capture_outer_element};
use super::component::{RawComponent, apply_fader_component, apply_mute_component, apply_pan_component, parse_component};
use super::types::{RawClip, RawTrack, RawTrackKind};
use crate::multitrack::MtError;
use crate::sesx::convert::{auto_mode_from_sesx, channel_format_from_sesx, fade_from_sesx, sesx_env_norm_to_db};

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
pub(super) fn parse_track(
    text: &str,
    reader: &mut Reader<&[u8]>,
    e: &BytesStart<'_>,
    kind: RawTrackKind,
    is_empty: bool,
) -> Result<RawTrack, MtError> {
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
