//! Media file path resolution and clip source extent estimation for `.sesx` sessions.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::session_file::resolve_path;
use crate::sesx::xml_read::{RawFile, RawTrack};

/// Resolve a `.sesx` `<file>` entry on disk using relative path, absolute path, and session subfolders.
pub(super) fn locate_sesx_media(sesx_dir: &Path, file: &RawFile) -> PathBuf {
    let mut candidates = Vec::new();
    if !file.relative_path.is_empty() {
        candidates.push(resolve_path(sesx_dir, &file.relative_path));
    }
    if !file.absolute_path.is_empty() {
        candidates.push(PathBuf::from(&file.absolute_path));
    }
    let fname = Path::new(&file.relative_path)
        .file_name()
        .or_else(|| Path::new(&file.absolute_path).file_name())
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .or_else(|| {
            file.relative_path
                .rsplit(['/', '\\'])
                .next()
                .filter(|s| !s.is_empty())
                .or_else(|| file.absolute_path.rsplit(['/', '\\']).next().filter(|s| !s.is_empty()))
                .map(str::to_string)
        });
    if let Some(name) = fname {
        candidates.push(sesx_dir.join(&name));
        candidates.push(sesx_dir.join("Imported Files").join(&name));
        candidates.push(sesx_dir.join("Recorded").join(&name));
    }
    for c in &candidates {
        if c.is_file() {
            return c.canonicalize().unwrap_or_else(|_| c.clone());
        }
    }
    candidates.into_iter().next().unwrap_or_else(|| sesx_dir.join(format!("file_{}.wav", file.id)))
}

/// Compute the maximum required source frame extent per `file_id` across all tracks.
pub(super) fn compute_max_clip_src_ends(tracks: &[RawTrack]) -> HashMap<&str, u64> {
    let mut max_clip_src_end: HashMap<&str, u64> = HashMap::new();
    for tr in tracks {
        for cl in &tr.clips {
            let need = cl.source_out_point.max(cl.end_point.saturating_sub(cl.start_point)).max(1) as u64;
            let entry = max_clip_src_end.entry(cl.file_id.as_str()).or_insert(0);
            *entry = (*entry).max(need);
        }
    }
    max_clip_src_end
}
