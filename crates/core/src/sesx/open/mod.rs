//! Open an XML `.sesx` 1.9 session file into a live [`Multitrack`] session.

mod media;
mod session;
mod tracks;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use soundcraft_model::{Clip, Route};

use super::xml_read::{RawTrackKind, parse_sesx_xml};
use super::{SesxPassthrough, err};
use crate::multitrack::{MAX_SESSION_MEDIA_SAMPLES, MtError, Multitrack};
use crate::session_file::MAX_SESSION_FILE_BYTES;
use media::MediaLoader;
use session::{build_base_session, import_xmp_markers};
use tracks::{build_audio_clip, populate_track, register_tracks};

/// Open an XML `.sesx` session file into a live [`Multitrack`] session.
///
/// Missing or unreadable media files are left offline and reported in the returned message list
/// rather than failing the open.
pub fn open_sesx(path: &Path) -> Result<(Multitrack, Vec<String>), MtError> {
    open_sesx_within(path, MAX_SESSION_MEDIA_SAMPLES)
}

/// [`open_sesx`] with room for `limit` samples of media; what does not fit opens offline.
pub(crate) fn open_sesx_within(path: &Path, limit: u64) -> Result<(Multitrack, Vec<String>), MtError> {
    let path = std::path::absolute(path).map_err(|e| MtError(format!("bad path {}: {e}", path.display())))?;
    let meta = std::fs::metadata(&path).map_err(|e| MtError(format!("cannot read {}: {e}", path.display())))?;
    if meta.len() > MAX_SESSION_FILE_BYTES {
        return err(format!("{} is too big to be a session file", path.display()));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| MtError(format!("cannot read {}: {e}", path.display())))?;
    let raw = parse_sesx_xml(&text)?;

    let sesx_dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let sesx_dir = sesx_dir.canonicalize().unwrap_or(sesx_dir);
    let session_name = path.file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or("Session").to_string();

    let (mut session, master_id, rate) = build_base_session(session_name, &raw);

    let mut passthrough = SesxPassthrough {
        app_version: raw.app_version,
        app_build: raw.app_build,
        audio_device_xml: raw.audio_device_xml,
        metronome_xml: raw.metronome_xml,
        properties_xml: raw.properties_xml,
        xmp_xml: raw.xmp_xml.clone(),
        clip_groups_xml: raw.clip_groups_xml,
        ..SesxPassthrough::default()
    };

    let mut loader = MediaLoader::new(&sesx_dir, rate, &raw.files, &raw.tracks, limit);

    // First pass: register all bus tracks so audio tracks can resolve their `trackOutput` bus routes.
    let (bus_xml_to_id, created_tracks) = register_tracks(&mut session, master_id, &raw.tracks);

    // Second pass: populate track parameters, routing, automation, and clips.
    for (tid, tr) in created_tracks {
        if !tr.xml_id.is_empty() {
            passthrough.track_xml_ids.insert(tid, tr.xml_id.clone());
        }
        if let Some(ref rack) = tr.rack_xml {
            passthrough.track_racks.insert(tid, rack.clone());
        }
        if let Some(ref eq) = tr.eq_xml {
            passthrough.track_eqs.insert(tid, eq.clone());
        }

        // Prepare clip sources before mutably borrowing the track.
        let mut built_clips: Vec<(Clip, Option<String>)> = Vec::with_capacity(tr.clips.len());
        if tr.kind == RawTrackKind::Audio {
            for cl in &tr.clips {
                let Some(src_id) = loader.resolve_source(&mut session, cl, tr.format) else {
                    continue;
                };
                built_clips.push(build_audio_clip(&mut session, cl, src_id));
            }
        }

        let output_route = if tr.kind == RawTrackKind::Master {
            Route::Main
        } else if tr.output_type == "trackID" {
            bus_xml_to_id.get(&tr.output_id).copied().map_or(Route::Main, Route::Bus)
        } else {
            Route::Main
        };

        populate_track(&mut session, tid, tr, output_route, built_clips, &mut passthrough);
    }

    import_xmp_markers(&mut session, passthrough.xmp_xml.as_deref(), rate.hz());

    let messages = loader.into_messages();
    session.sanitize();
    log::info!(
        target: "wavcraft_core::sesx",
        "opened .sesx {:?}: {} track(s), {} source(s), {} offline",
        session.name,
        session.tracks.len(),
        session.sources.len(),
        messages.len()
    );
    let punch = crate::mtrecord::Punch::new(session.sample_rate.samples(crate::mtrecord::DEFAULT_PREROLL_S));
    let mt = Multitrack {
        session,
        takes: Vec::new(),
        punch,
        tempo_meta: BTreeMap::new(),
        file: Some(path),
        clip_types: HashMap::new(),
        type_filter: None,
        sesx_meta: Some(passthrough),
    };
    Ok((mt, messages))
}
