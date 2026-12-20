//! SESX `<component>` parsing and parameter/keyframe extraction for fader, mute, and panner components.

use std::collections::HashMap;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::attrs::{attr_f32, attr_f64, attr_i64, attr_map};
use super::types::RawKeyframe;
use crate::multitrack::MtError;
use crate::sesx::convert::linear_to_db;

#[derive(Default)]
pub(super) struct RawComponent {
    pub(super) id: String,
    params_by_name: HashMap<String, f64>,
    params_by_index: HashMap<u32, f64>,
    keyframes: HashMap<String, Vec<RawKeyframe>>,
}

/// Parse a SESX `component` element, collecting static parameters by name/index and automation keyframes.
pub(super) fn parse_component(reader: &mut Reader<&[u8]>, e: &BytesStart<'_>, is_empty: bool) -> Result<RawComponent, MtError> {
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
pub(super) fn apply_fader_component(comp: &RawComponent) -> (f32, Vec<RawKeyframe>) {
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
pub(super) fn apply_mute_component(comp: &RawComponent) -> (bool, Vec<RawKeyframe>) {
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
pub(super) fn apply_pan_component(comp: &RawComponent) -> (f32, Vec<RawKeyframe>) {
    let pan = comp.params_by_name.get("Pan").or_else(|| comp.params_by_index.get(&0)).copied().unwrap_or(0.0) as f32;
    let kfs = comp
        .keyframes
        .get("Pan")
        .or_else(|| comp.keyframes.get("0"))
        .map(|list| list.iter().map(|k| RawKeyframe { offset: k.offset, value: k.value }).collect())
        .unwrap_or_default();
    (pan.clamp(-100.0, 100.0), kfs)
}
