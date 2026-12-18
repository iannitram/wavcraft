//! Save a [`Multitrack`] session as an XML `.sesx` 1.9 session file atomically.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use quick_xml::escape::escape as xml_escape;
use soundcraft_audio_io::{BitDepth, EncodeOptions};
use soundcraft_model::{BusId, Clip, ClipContent, Route, Session, SourceId, Track, TrackId, TrackKind};

use super::convert::{
    auto_mode_to_sesx, bit_depth_to_sesx, channel_format_to_sesx, db_to_linear, fade_type_to_sesx, media_handler_for_path, pan_model_to_sesx,
    rgb_to_hue,
};
use super::{COMP_FADER, COMP_MUTE, COMP_PANNER, SESX_EXTENSION, SesxPassthrough, err};
use crate::multitrack::{MtError, Multitrack};
use crate::save::write_file_atomic;
use crate::session_file::{SaveReport, relative_path, resolve_path};

/// Build a filesystem-safe WAV filename (`<id>-<name>.wav`) for exporting an unbacked audio source.
fn media_wav_name(id: SourceId, name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(40).collect();
    format!("{}-{}.wav", id.0, if clean.is_empty() { "audio".to_string() } else { clean })
}

/// Derive a stable UUIDv4-formatted GUID from `tag` and `id` so saved SESX components keep reproducible IDs.
fn deterministic_guid(tag: &str, id: u64) -> String {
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
fn write_indented_block(out: &mut String, block: &str, indent: &str) {
    for line in block.lines() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            out.push('\n');
        } else {
            let _ = writeln!(out, "{indent}{}", trimmed.trim_start());
        }
    }
}

struct MaterializedSources {
    exported: usize,
    offline: usize,
    src_to_file_id: HashMap<SourceId, usize>,
    xml_files: Vec<(usize, String, String, &'static str)>,
    new_paths: Vec<(SourceId, String)>,
}

fn materialize_sources(session: &Session, dir_c: &Path, media_dir: &Path) -> Result<MaterializedSources, MtError> {
    let mut exported = 0usize;
    let mut offline = 0usize;
    let mut src_to_file_id: HashMap<SourceId, usize> = HashMap::new();
    let mut path_to_file_id: HashMap<String, usize> = HashMap::new();
    let mut xml_files: Vec<(usize, String, String, &'static str)> = Vec::new();
    let mut new_paths: Vec<(SourceId, String)> = Vec::new();

    for src in &session.sources {
        let current = PathBuf::from(&src.path);
        let backed = current.is_absolute() && current.is_file() && !src.unsaved;
        let real = if backed {
            current.canonicalize().unwrap_or(current)
        } else if let Some(audio) = session.pool.get(src.id) {
            std::fs::create_dir_all(media_dir).map_err(|e| MtError(format!("cannot make {}: {e}", media_dir.display())))?;
            let opts = EncodeOptions { bit_depth: BitDepth::Float32, ..EncodeOptions::default() };
            let bytes = soundcraft_audio_io::encode(&audio.buffer, &opts).map_err(|e| MtError(format!("cannot write {}: {e}", src.name)))?;
            let target = media_dir.join(media_wav_name(src.id, &src.name));
            write_file_atomic(&target, &bytes, true).map_err(|e| MtError(format!("cannot write {}: {e}", target.display())))?;
            exported += 1;
            target
        } else {
            offline += 1;
            resolve_path(dir_c, &src.path)
        };
        let abs_str = real.to_string_lossy().into_owned();
        let rel_str = relative_path(dir_c, &real).unwrap_or_else(|| abs_str.clone());
        let fid = if let Some(&existing) = path_to_file_id.get(&abs_str) {
            existing
        } else {
            let next = xml_files.len();
            path_to_file_id.insert(abs_str.clone(), next);
            xml_files.push((next, abs_str.clone(), rel_str, media_handler_for_path(&real)));
            next
        };
        src_to_file_id.insert(src.id, fid);
        new_paths.push((src.id, abs_str));
    }

    Ok(MaterializedSources { exported, offline, src_to_file_id, xml_files, new_paths })
}

/// Assign stable XML track IDs (master = 10000, audio/bus = preserved or 10001+).
fn assign_track_xml_ids(tracks: &[Track], meta: Option<&SesxPassthrough>) -> (HashMap<TrackId, String>, HashMap<BusId, String>) {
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
fn write_audio_clip(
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

#[allow(clippy::too_many_arguments)]
fn write_track(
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

fn write_session_state(xml: &mut String, session: &Session, meta: Option<&SesxPassthrough>) {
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

fn write_files_section(xml: &mut String, xml_files: &[(usize, String, String, &'static str)], meta: Option<&SesxPassthrough>) {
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

/// Save `mt` as an XML `.sesx` 1.9 session file atomically.
///
/// Any audio source with no backing file on disk is written as WAV into `<stem>-media/` so no
/// audio is lost. Preserved host XML blocks in `mt.sesx_meta` are carried across untouched.
pub fn save_sesx(mt: &mut Multitrack, path: &Path) -> Result<SaveReport, MtError> {
    let mut path = std::path::absolute(path).map_err(|e| MtError(format!("bad path {}: {e}", path.display())))?;
    if path.extension().is_none() {
        path.set_extension(SESX_EXTENSION);
    }
    let Some(dir) = path.parent().map(Path::to_path_buf) else { return err("no folder to save in") };
    std::fs::create_dir_all(&dir).map_err(|e| MtError(format!("cannot make {}: {e}", dir.display())))?;
    let dir_c = dir.canonicalize().map_err(|e| MtError(format!("cannot reach {}: {e}", dir.display())))?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("session").to_string();
    let media_dir = dir_c.join(format!("{stem}-media"));

    let mat = materialize_sources(&mt.session, &dir_c, &media_dir)?;

    let meta = mt.sesx_meta.as_ref();
    let app_ver = meta.map(|m| m.app_version.as_str()).filter(|s| !s.is_empty()).unwrap_or("25.0");
    let app_build = meta.map(|m| m.app_build.as_str()).filter(|s| !s.is_empty()).unwrap_or("25.0.0.0");

    let (track_xml_ids, bus_to_xml_id) = assign_track_xml_ids(&mt.session.tracks, meta);

    let duration = mt.session.content_end().max(mt.session.sample_rate.samples(30.0));
    let master_fmt = mt.master_format();

    let mut xml = String::with_capacity(8192);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n");
    xml.push_str("<!DOCTYPE sesx>\n");
    xml.push_str("<sesx version=\"1.9\">\n\n");
    let _ = writeln!(
        xml,
        "  <session appBuild=\"{}\" appVersion=\"{}\" audioChannelType=\"{}\" bitDepth=\"{}\" duration=\"{}\" sampleRate=\"{}\">",
        xml_escape(app_build),
        xml_escape(app_ver),
        channel_format_to_sesx(master_fmt),
        bit_depth_to_sesx(mt.session.bit_depth),
        duration,
        mt.session.sample_rate.hz(),
    );
    xml.push_str("    <tracks>\n");

    let mut next_clip_xml_id: u64 = 0;
    // Write Audio tracks first, then Bus (Aux) tracks, then Master last.
    let ordered: Vec<_> = mt
        .session
        .tracks
        .iter()
        .filter(|t| t.kind == TrackKind::Audio)
        .chain(mt.session.tracks.iter().filter(|t| t.kind == TrackKind::Aux))
        .chain(mt.session.tracks.iter().filter(|t| t.kind == TrackKind::Master))
        .collect();

    for (track_idx, t) in (1..).zip(ordered) {
        let xid = track_xml_ids.get(&t.id).map_or("10001", String::as_str);
        write_track(&mut xml, &mt.session, t, track_idx, xid, &bus_to_xml_id, &mat.src_to_file_id, meta, &mut next_clip_xml_id);
    }

    xml.push_str("    </tracks>\n");
    write_session_state(&mut xml, &mt.session, meta);
    xml.push_str("  </session>\n\n");
    write_files_section(&mut xml, &mat.xml_files, meta);
    xml.push_str("\n</sesx>\n");

    write_file_atomic(&path, xml.as_bytes(), true).map_err(|e| MtError(format!("cannot save {}: {e}", path.display())))?;
    for (id, real) in mat.new_paths {
        if let Some(s) = mt.session.sources.iter_mut().find(|s| s.id == id) {
            s.path = real;
            s.unsaved = false;
        }
    }
    log::info!(
        target: "wavcraft_core::sesx",
        "saved .sesx {:?}: {} source(s), {} written to media folder, {} offline",
        mt.session.name,
        mt.session.sources.len(),
        mat.exported,
        mat.offline
    );
    mt.file = Some(path.clone());
    Ok(SaveReport { path, exported: mat.exported, offline: mat.offline })
}
