//! Audio source materialization and WAV export for `.sesx` saving.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use soundcraft_audio_io::{BitDepth, EncodeOptions};
use soundcraft_model::{Session, SourceId};

use super::super::convert::media_handler_for_path;
use crate::multitrack::MtError;
use crate::save::write_file_atomic;
use crate::session_file::{relative_path, resolve_path};

/// Build a filesystem-safe WAV filename (`<id>-<name>.wav`) for exporting an unbacked audio source.
fn media_wav_name(id: SourceId, name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(40).collect();
    format!("{}-{}.wav", id.0, if clean.is_empty() { "audio".to_string() } else { clean })
}

pub(super) struct MaterializedSources {
    pub(super) exported: usize,
    pub(super) offline: usize,
    pub(super) src_to_file_id: HashMap<SourceId, usize>,
    pub(super) xml_files: Vec<(usize, String, String, &'static str)>,
    pub(super) new_paths: Vec<(SourceId, String)>,
}

pub(super) fn materialize_sources(session: &Session, dir_c: &Path, media_dir: &Path) -> Result<MaterializedSources, MtError> {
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
