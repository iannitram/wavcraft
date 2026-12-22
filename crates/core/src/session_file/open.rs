use std::path::Path;

use soundcraft_model::{ChannelFormat, Session};

use super::{MAX_SESSION_FILE_BYTES, err, resolve_path};
use crate::multitrack::{MAX_SESSION_MEDIA_SAMPLES, MediaBudget, MtError, Multitrack};

impl Multitrack {
    /// Open a session file (`.wcsession` or `.sesx`). Returns the session and one message per source left offline.
    pub fn open_from(path: &Path) -> Result<(Multitrack, Vec<String>), MtError> {
        Multitrack::open_within(path, MAX_SESSION_MEDIA_SAMPLES)
    }

    /// [`Multitrack::open_from`] with room for `limit` samples of media; what does not fit opens offline.
    pub(crate) fn open_within(path: &Path, limit: u64) -> Result<(Multitrack, Vec<String>), MtError> {
        if crate::sesx::is_sesx_path(path) {
            return crate::sesx::open_sesx_within(path, limit);
        }
        let path = std::path::absolute(path).map_err(|e| MtError(format!("bad path {}: {e}", path.display())))?;
        let meta = std::fs::metadata(&path).map_err(|e| MtError(format!("cannot read {}: {e}", path.display())))?;
        if meta.len() > MAX_SESSION_FILE_BYTES {
            return err(format!("{} is too big to be a session file", path.display()));
        }
        let text = std::fs::read_to_string(&path).map_err(|e| MtError(format!("cannot read {}: {e}", path.display())))?;
        let mut session: Session =
            Session::from_json(&text).map_err(|e| MtError(format!("{} is not a session this version can open: {e}", path.display())))?;
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let dir = dir.canonicalize().unwrap_or(dir);
        let mut messages = Vec::new();
        let rate = session.sample_rate.hz();
        let mut budget = MediaBudget::new(limit);
        let mut loaded = Vec::new();
        for src in &mut session.sources {
            let real = resolve_path(&dir, &src.path);
            src.path = real.to_string_lossy().into_owned();
            // The clip went on at the session's rate and with its track's channels (a mono file on a
            // stereo track is held as two channels), so the file is read back the same way before it is
            // compared with what was saved.
            let want = match src.channels {
                1 => Some(ChannelFormat::Mono),
                2 => Some(ChannelFormat::Stereo),
                _ => None,
            };
            let problem = match budget.read(&real, rate, want) {
                Err(e) => Some(e.0),
                Ok(a) if a.num_channels() != usize::from(src.channels) || a.frames() as u64 != src.frames => {
                    Some("it has changed since the session was saved".to_string())
                }
                Ok(a) => {
                    budget.keep(&a);
                    loaded.push((src.id, a));
                    None
                }
            };
            if let Some(p) = problem {
                messages.push(format!("\"{}\" is offline: {} ({p})", src.name, real.display()));
            }
        }
        for (id, a) in loaded {
            session.pool.insert(id, std::sync::Arc::new(soundcraft_model::SourceAudio::new(a)));
        }
        log::info!(
            target: "wavcraft_core::session_file",
            "opened session {:?}: {} source(s), {} offline",
            session.name,
            session.sources.len(),
            messages.len()
        );
        let punch = crate::mtrecord::Punch::new(session.sample_rate.samples(crate::mtrecord::DEFAULT_PREROLL_S));
        let mt = Multitrack {
            session,
            takes: Vec::new(),
            punch,
            tempo_meta: Default::default(),
            file: Some(path),
            clip_types: Default::default(),
            type_filter: None,
            sesx_meta: None,
        };
        Ok((mt, messages))
    }
}
