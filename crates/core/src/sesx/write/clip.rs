//! `<audioClip>` XML serialization for `.sesx` saving.

use std::fmt::Write as _;

use quick_xml::escape::escape as xml_escape;
use soundcraft_model::Clip;

use super::super::convert::{db_to_linear, fade_type_to_sesx, rgb_to_hue};
use super::super::{COMP_FADER, COMP_MUTE, COMP_PANNER};
use super::sections::{deterministic_guid, write_indented_block};

#[allow(clippy::too_many_arguments)]
pub(super) fn write_audio_clip(
    xml: &mut String,
    clip: &Clip,
    offset: i64,
    track_channels: usize,
    clip_xid: u64,
    fid: usize,
    is_online: bool,
    clip_rack: Option<&str>,
) {
    let sp = clip.start.max(0);
    let ep = sp.saturating_add(clip.length.max(1));
    let sip = offset.max(0);
    let stretch = if clip.stretch.is_finite() && clip.stretch > 0.0 { clip.stretch } else { 1.0 };
    let src_len = ((clip.length.max(1) as f64) / stretch).round().max(1.0) as i64;
    let sop = sip.saturating_add(src_len);
    let chue = clip.color.map_or(-1.0, rgb_to_hue);
    let chue_str = if chue < 0.0 { "-1".to_string() } else { format!("{chue:.1}") };
    let is_offline = if is_online { "false" } else { "true" };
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

    if let Some(crack) = clip_rack {
        write_indented_block(xml, crack, "          ");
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
    for ch in 0..track_channels {
        let _ = writeln!(xml, "            <channel index=\"{ch}\" sourceIndex=\"{ch}\"/>");
    }
    xml.push_str("          </channelMap>\n");
    xml.push_str("        </audioClip>\n");
}
