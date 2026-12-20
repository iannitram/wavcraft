use std::path::{Path, PathBuf};

use soundcraft_audio_io::{BitDepth, EncodeOptions};
use soundcraft_model::SourceId;

use super::paths::media_name;
use super::{EXTENSION, SaveReport, err, relative_path, resolve_path};
use crate::multitrack::{MtError, Multitrack};
use crate::save::write_file_atomic;

impl Multitrack {
    /// Save to `path` (`.sesx` writes SESX 1.9 XML; otherwise the extension [`EXTENSION`] is used).
    pub fn save_to(&mut self, path: &Path) -> Result<SaveReport, MtError> {
        if crate::sesx::is_sesx_path(path) {
            return crate::sesx::save_sesx(self, path);
        }
        let mut path = std::path::absolute(path).map_err(|e| MtError(format!("bad path {}: {e}", path.display())))?;
        if path.extension().is_none() {
            path.set_extension(EXTENSION);
        }
        let Some(dir) = path.parent().map(Path::to_path_buf) else { return err("no folder to save in") };
        std::fs::create_dir_all(&dir).map_err(|e| MtError(format!("cannot make {}: {e}", dir.display())))?;
        let dir_c = dir.canonicalize().map_err(|e| MtError(format!("cannot reach {}: {e}", dir.display())))?;
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("session").to_string();
        let media_dir = dir_c.join(format!("{stem}-media"));

        let mut out = self.session.clone();
        let mut new_paths: Vec<(SourceId, String)> = Vec::new();
        let (mut exported, mut offline) = (0, 0);
        for src in &mut out.sources {
            let current = PathBuf::from(&src.path);
            let backed = current.is_absolute() && current.is_file();
            let real = if backed {
                current.canonicalize().unwrap_or(current)
            } else if let Some(audio) = self.session.pool.get(src.id) {
                std::fs::create_dir_all(&media_dir).map_err(|e| MtError(format!("cannot make {}: {e}", media_dir.display())))?;
                let opts = EncodeOptions { bit_depth: BitDepth::Float32, ..EncodeOptions::default() };
                let bytes = soundcraft_audio_io::encode(&audio.buffer, &opts).map_err(|e| MtError(format!("cannot write {}: {e}", src.name)))?;
                let target = media_dir.join(media_name(src.id, &src.name));
                write_file_atomic(&target, &bytes, true).map_err(|e| MtError(format!("cannot write {}: {e}", target.display())))?;
                exported += 1;
                target
            } else {
                offline += 1;
                resolve_path(&dir_c, &src.path)
            };
            let stored = relative_path(&dir_c, &real).unwrap_or_else(|| real.to_string_lossy().into_owned());
            src.path = stored;
            src.unsaved = false;
            new_paths.push((src.id, real.to_string_lossy().into_owned()));
        }
        let json = out.to_json().map_err(|e| MtError(e.to_string()))?;
        write_file_atomic(&path, json.as_bytes(), true).map_err(|e| MtError(format!("cannot save {}: {e}", path.display())))?;
        for (id, real) in new_paths {
            if let Some(s) = self.session.sources.iter_mut().find(|s| s.id == id) {
                s.path = real;
                s.unsaved = false;
            }
        }
        log::info!(
            target: "wavcraft_core::session_file",
            "saved session {:?}: {} source(s), {exported} written to the media folder, {offline} offline",
            self.session.name,
            self.session.sources.len()
        );
        self.file = Some(path.clone());
        Ok(SaveReport { path, exported, offline })
    }
}
