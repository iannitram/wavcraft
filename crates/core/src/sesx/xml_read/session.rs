//! Top-level `.sesx` XML document parser.

use quick_xml::Reader;
use quick_xml::events::Event;

use super::attrs::{attr_f64, attr_i32, attr_i64, attr_map, capture_outer_element};
use super::track::parse_track;
use super::types::{RawFile, RawSesx, RawTrackKind};
use crate::multitrack::MtError;
use crate::sesx::convert::{bit_depth_from_sesx, channel_format_from_sesx};
use crate::sesx::err;

/// Parse a complete `.sesx` XML document into a `RawSesx` intermediate representation.
pub(in crate::sesx) fn parse_sesx_xml(text: &str) -> Result<RawSesx, MtError> {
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
