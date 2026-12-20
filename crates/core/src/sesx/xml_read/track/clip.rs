//! SESX `<audioClip>` XML element parser.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::components::apply_clip_component;
use crate::multitrack::MtError;
use crate::sesx::convert::fade_from_sesx;
use crate::sesx::xml_read::attrs::{attr_bool, attr_f32, attr_i32, attr_i64, attr_map, capture_outer_element};
use crate::sesx::xml_read::component::parse_component;
use crate::sesx::xml_read::types::RawClip;

/// Parse an `audioClip` element including timeline/source points, fades, gain/mute components, and effects rack.
pub(super) fn parse_clip(text: &str, reader: &mut Reader<&[u8]>, e: &BytesStart<'_>, is_empty: bool) -> Result<RawClip, MtError> {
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
