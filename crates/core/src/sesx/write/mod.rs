//! Save a [`Multitrack`] session as an XML `.sesx` 1.9 session file atomically.

mod clip;
mod sections;
mod sources;
mod track;

use std::fmt::Write as _;
use std::path::Path;

use quick_xml::escape::escape as xml_escape;
use soundcraft_model::TrackKind;

use self::sections::{write_files_section, write_session_state};
use self::sources::materialize_sources;
use self::track::{assign_track_xml_ids, write_track};
use super::convert::{bit_depth_to_sesx, channel_format_to_sesx};
use super::{SESX_EXTENSION, err};
use crate::multitrack::{MtError, Multitrack};
use crate::save::write_file_atomic;
use crate::session_file::SaveReport;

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
