//! SESX track (`<audioTrack>`, `<busTrack>`, `<masterTrack>`) and `<audioClip>` XML parsers.

mod clip;
mod components;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::attrs::{attr_bool, attr_f32, attr_map, capture_outer_element};
use super::component::parse_component;
use super::types::{RawTrack, RawTrackKind};
use crate::multitrack::MtError;
use clip::parse_clip;
use components::{apply_audio_params, apply_track_component};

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
    let (mut in_track_params, mut in_name, mut in_audio_params) = (false, false, false);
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
                    "name" if in_track_params => in_name = true,
                    "trackAudioParameters" => {
                        in_audio_params = true;
                        apply_audio_params(&mut track, &sa);
                    }
                    "trackOutput" if in_audio_params => {
                        track.output_type = sa.get("type").cloned().unwrap_or_default();
                        track.output_id = sa.get("outputID").cloned().unwrap_or_default();
                        reader.read_to_end(se.to_end().name()).map_err(|err| MtError(format!("malformed .sesx XML: {err}")))?;
                    }
                    "component" if in_audio_params => {
                        if sa.get("id").map(String::as_str) == Some("trackEQ") {
                            track.eq_xml = Some(capture_outer_element(text, reader, before, &se, false)?);
                        } else {
                            let comp = parse_component(reader, &se, false)?;
                            apply_track_component(&mut track, &comp);
                        }
                    }
                    "effectsRack" => track.rack_xml = Some(capture_outer_element(text, reader, before, &se, false)?),
                    "audioClip" => track.clips.push(parse_clip(text, reader, &se, false)?),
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
                    "trackAudioParameters" => apply_audio_params(&mut track, &sa),
                    "trackOutput" if in_audio_params => {
                        track.output_type = sa.get("type").cloned().unwrap_or_default();
                        track.output_id = sa.get("outputID").cloned().unwrap_or_default();
                    }
                    "component" if in_audio_params => {
                        if sa.get("id").map(String::as_str) == Some("trackEQ") {
                            track.eq_xml = Some(capture_outer_element(text, reader, before, &se, true)?);
                        } else {
                            let comp = parse_component(reader, &se, true)?;
                            apply_track_component(&mut track, &comp);
                        }
                    }
                    "effectsRack" => track.rack_xml = Some(capture_outer_element(text, reader, before, &se, true)?),
                    "audioClip" => track.clips.push(parse_clip(text, reader, &se, true)?),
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
