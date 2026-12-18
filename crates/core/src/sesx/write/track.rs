//! Track XML ID allocation and track serialization (`<audioTrack>`, `<busTrack>`, `<masterTrack>`).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use quick_xml::escape::escape as xml_escape;
use soundcraft_model::{BusId, ClipContent, Route, Session, SourceId, Track, TrackId, TrackKind};

use super::super::convert::{auto_mode_to_sesx, channel_format_to_sesx, db_to_linear, pan_model_to_sesx, rgb_to_hue};
use super::super::{COMP_FADER, COMP_MUTE, COMP_PANNER, SesxPassthrough};
use super::clip::write_audio_clip;
use super::sections::{deterministic_guid, write_indented_block};

/// Assign stable XML track IDs (master = 10000, audio/bus = preserved or 10001+).
pub(super) fn assign_track_xml_ids(tracks: &[Track], meta: Option<&SesxPassthrough>) -> (HashMap<TrackId, String>, HashMap<BusId, String>) {
    let mut used_xml_ids: HashSet<String> = HashSet::from(["10000".to_string()]);
    let mut track_xml_ids: HashMap<TrackId, String> = HashMap::new();
    let mut bus_to_xml_id: HashMap<BusId, String> = HashMap::new();
    let mut next_xml_num: u64 = 10001;

    for t in tracks {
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

    (track_xml_ids, bus_to_xml_id)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn write_track(
    xml: &mut String,
    session: &Session,
    t: &Track,
    track_idx: usize,
    xid: &str,
    bus_to_xml_id: &HashMap<BusId, String>,
    src_to_file_id: &HashMap<SourceId, usize>,
    meta: Option<&SesxPassthrough>,
    next_clip_xml_id: &mut u64,
) {
    let tag = match t.kind {
        TrackKind::Audio => "audioTrack",
        TrackKind::Aux => "busTrack",
        TrackKind::Master => "masterTrack",
        _ => return,
    };
    let visible = if t.hidden { "false" } else { "true" };
    let _ =
        writeln!(xml, "      <{tag} automationLaneOpenState=\"false\" id=\"{xid}\" index=\"{track_idx}\" select=\"false\" visible=\"{visible}\">");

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
        write_indented_block(xml, eq_xml, "          ");
    }
    xml.push_str("        </trackAudioParameters>\n");

    if let Some(rack_xml) = meta.and_then(|m| m.track_racks.get(&t.id)) {
        write_indented_block(xml, rack_xml, "        ");
    }

    if t.kind == TrackKind::Audio {
        for clip in t.clips() {
            let ClipContent::Audio { source, offset } = clip.content else { continue };
            let Some(&fid) = src_to_file_id.get(&source) else { continue };
            let clip_xid = *next_clip_xml_id;
            *next_clip_xml_id += 1;
            let is_online = session.pool.contains(source);
            let clip_rack = meta.and_then(|m| m.clip_racks.get(&clip.id)).map(String::as_str);
            write_audio_clip(xml, clip, offset, t.channels(), clip_xid, fid, is_online, clip_rack);
        }
    }
    xml.push_str("        <editParameter parameterIndex=\"0\" slotIndex=\"4294967280\"/>\n");
    let _ = writeln!(xml, "      </{tag}>");
}
