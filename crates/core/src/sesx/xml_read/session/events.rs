//! Event handlers for top-level `.sesx` XML elements.

use quick_xml::Reader;
use quick_xml::events::BytesStart;

use super::super::attrs::{attr_f64, attr_i32, attr_i64, attr_map, capture_outer_element};
use super::super::track::parse_track;
use super::super::types::{RawFile, RawSesx, RawTrackKind};
use super::ParseState;
use crate::multitrack::MtError;
use crate::sesx::convert::{bit_depth_from_sesx, channel_format_from_sesx};

/// Handle a `Start` XML event inside the top-level `.sesx` reader loop.
pub(super) fn handle_start(
    text: &str,
    reader: &mut Reader<&[u8]>,
    se: &BytesStart<'_>,
    before: usize,
    state: &mut ParseState,
    out: &mut RawSesx,
) -> Result<(), MtError> {
    let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
    let sa = attr_map(se);
    match tag.as_str() {
        "sesx" => state.saw_sesx = true,
        "session" if state.saw_sesx => {
            state.in_session = true;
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
        "sessionState" if state.in_session => {
            state.in_session_state = true;
            out.playhead = attr_i64(&sa, "ctiPosition", 0).max(0);
            out.smpte_start = attr_i64(&sa, "smpteStart", 0).max(0);
        }
        "selectionState" if state.in_session_state => {
            out.sel_start = attr_i64(&sa, "selectionStart", 0).max(0);
            out.sel_dur = attr_i64(&sa, "selectionDuration", 0).max(0);
            reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("invalid .sesx XML: {err}")))?;
        }
        "timeFormatState" if state.in_session_state => {
            out.bpm = attr_f64(&sa, "beatsPerMinute", 0.0);
            out.beats_per_bar = attr_i32(&sa, "beatsPerBar", 4).clamp(1, 32) as u8;
            out.note_length = attr_i32(&sa, "noteLength", 4).clamp(1, 32) as u8;
            reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("invalid .sesx XML: {err}")))?;
        }
        "tracks" if state.in_session => state.in_tracks = true,
        "audioTrack" if state.in_tracks => out.tracks.push(parse_track(text, reader, se, RawTrackKind::Audio, false)?),
        "busTrack" if state.in_tracks => out.tracks.push(parse_track(text, reader, se, RawTrackKind::Bus, false)?),
        "masterTrack" if state.in_tracks => out.tracks.push(parse_track(text, reader, se, RawTrackKind::Master, false)?),
        "videoTrack" if state.in_tracks => {
            reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("invalid .sesx XML: {err}")))?;
        }
        "xmpMetadata" if state.in_session => out.xmp_xml = Some(capture_outer_element(text, reader, before, se, false)?),
        "clipGroups" if state.in_session => out.clip_groups_xml = Some(capture_outer_element(text, reader, before, se, false)?),
        "metronome" if state.in_session => out.metronome_xml = Some(capture_outer_element(text, reader, before, se, false)?),
        "properties" if state.in_session => out.properties_xml = Some(capture_outer_element(text, reader, before, se, false)?),
        "files" if state.saw_sesx => state.in_files = true,
        "file" if state.in_files => {
            out.files.push(RawFile {
                id: sa.get("id").cloned().unwrap_or_default(),
                relative_path: sa.get("relativePath").cloned().unwrap_or_default(),
                absolute_path: sa.get("absolutePath").cloned().unwrap_or_default(),
            });
            reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("invalid .sesx XML: {err}")))?;
        }
        "audioDevice" if state.saw_sesx => out.audio_device_xml = Some(capture_outer_element(text, reader, before, se, false)?),
        _ => {}
    }
    Ok(())
}

/// Handle an `Empty` XML event inside the top-level `.sesx` reader loop.
pub(super) fn handle_empty(
    text: &str,
    reader: &mut Reader<&[u8]>,
    se: &BytesStart<'_>,
    before: usize,
    state: &ParseState,
    out: &mut RawSesx,
) -> Result<(), MtError> {
    let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
    let sa = attr_map(se);
    match tag.as_str() {
        "selectionState" if state.in_session_state => {
            out.sel_start = attr_i64(&sa, "selectionStart", 0).max(0);
            out.sel_dur = attr_i64(&sa, "selectionDuration", 0).max(0);
        }
        "timeFormatState" if state.in_session_state => {
            out.bpm = attr_f64(&sa, "beatsPerMinute", 0.0);
            out.beats_per_bar = attr_i32(&sa, "beatsPerBar", 4).clamp(1, 32) as u8;
            out.note_length = attr_i32(&sa, "noteLength", 4).clamp(1, 32) as u8;
        }
        "audioTrack" if state.in_tracks => out.tracks.push(parse_track(text, reader, se, RawTrackKind::Audio, true)?),
        "busTrack" if state.in_tracks => out.tracks.push(parse_track(text, reader, se, RawTrackKind::Bus, true)?),
        "masterTrack" if state.in_tracks => out.tracks.push(parse_track(text, reader, se, RawTrackKind::Master, true)?),
        "file" if state.in_files => {
            out.files.push(RawFile {
                id: sa.get("id").cloned().unwrap_or_default(),
                relative_path: sa.get("relativePath").cloned().unwrap_or_default(),
                absolute_path: sa.get("absolutePath").cloned().unwrap_or_default(),
            });
        }
        "xmpMetadata" if state.in_session => out.xmp_xml = Some(capture_outer_element(text, reader, before, se, true)?),
        "clipGroups" if state.in_session => out.clip_groups_xml = Some(capture_outer_element(text, reader, before, se, true)?),
        "metronome" if state.in_session => out.metronome_xml = Some(capture_outer_element(text, reader, before, se, true)?),
        "properties" if state.in_session => out.properties_xml = Some(capture_outer_element(text, reader, before, se, true)?),
        "audioDevice" if state.saw_sesx => out.audio_device_xml = Some(capture_outer_element(text, reader, before, se, true)?),
        _ => {}
    }
    Ok(())
}
