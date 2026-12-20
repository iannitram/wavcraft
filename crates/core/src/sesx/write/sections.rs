//! XML formatting helpers and session-level `.sesx` sections (`<sessionState>`, `<files>`).

use std::fmt::Write as _;

use quick_xml::escape::escape as xml_escape;
use soundcraft_model::Session;

use super::super::SesxPassthrough;

/// Derive a stable UUIDv4-formatted GUID from `tag` and `id` so saved SESX components keep reproducible IDs.
pub(super) fn deterministic_guid(tag: &str, id: u64) -> String {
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
pub(super) fn write_indented_block(out: &mut String, block: &str, indent: &str) {
    for line in block.lines() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            out.push('\n');
        } else {
            let _ = writeln!(out, "{indent}{}", trimmed.trim_start());
        }
    }
}

pub(super) fn write_session_state(xml: &mut String, session: &Session, meta: Option<&SesxPassthrough>) {
    let bpm = session.tempo.tempos().first().map_or(120.0, |e| e.bpm);
    let (beats_per_bar, note_len) = session.tempo.meters().first().map_or((4, 4), |m| (m.numerator, m.denominator));

    let sel = session.edit.selection;
    let sel_start = sel.start.max(0);
    let sel_dur = sel.end.saturating_sub(sel.start).max(0);
    let _ = writeln!(xml, "    <sessionState ctiPosition=\"{}\" smpteStart=\"{}\">", session.edit.playhead.max(0), session.timecode_start.max(0),);
    let _ = writeln!(xml, "      <selectionState selectionDuration=\"{sel_dur}\" selectionStart=\"{sel_start}\"/>");
    xml.push_str("      <viewState horizontalViewDuration=\"0\" horizontalViewStart=\"0\" trackControlsWidth=\"0\" verticalScrollOffset=\"0\"/>\n");
    let _ = writeln!(
        xml,
        "      <timeFormatState beatsPerBar=\"{beats_per_bar}\" beatsPerMinute=\"{bpm}\" customFrameRate=\"0\" linkToDefaultTimeSettings=\"false\" noteLength=\"{note_len}\" subdivisions=\"16\" timeCodeDropFrame=\"false\" timeCodeFrameRate=\"30\" timeCodeNTSC=\"false\" timeFormat=\"timeFormatDecimal\"/>"
    );
    xml.push_str("      <mixingOptionState defaultPanModeLogarithmic=\"false\" panPower=\"-3\" playOverlappingClips=\"false\"/>\n");
    xml.push_str("    </sessionState>\n");

    if let Some(xmp) = meta.and_then(|m| m.xmp_xml.as_deref()) {
        write_indented_block(xml, xmp, "    ");
    }
    if let Some(cg) = meta.and_then(|m| m.clip_groups_xml.as_deref()) {
        write_indented_block(xml, cg, "    ");
    } else {
        xml.push_str("    <clipGroups/>\n");
    }
    if let Some(metro) = meta.and_then(|m| m.metronome_xml.as_deref()) {
        write_indented_block(xml, metro, "    ");
    }
    if let Some(props) = meta.and_then(|m| m.properties_xml.as_deref()) {
        write_indented_block(xml, props, "    ");
    } else {
        xml.push_str("    <properties/>\n");
    }
}

pub(super) fn write_files_section(xml: &mut String, xml_files: &[(usize, String, String, &'static str)], meta: Option<&SesxPassthrough>) {
    if xml_files.is_empty() {
        xml.push_str("  <files/>\n");
    } else {
        xml.push_str("  <files>\n");
        for (fid, abs_p, rel_p, handler) in xml_files {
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
        write_indented_block(xml, dev, "  ");
    }
}
