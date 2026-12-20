//! The CD Layout view (f121): the track list with pause, title, performer and ISRC fields, the
//! total time against the disc limit, and Export (one WAV plus a CUE sheet). Also the control
//! verb `CD`, so a script can drive it. Burning a disc is not here (roadmap C243).

mod control;
mod ui;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use wavcraft_core::cd::{CdError, CdLayout};
use wavcraft_core::io::OpenOptions;

#[derive(Default)]
pub struct CdView {
    pub layout: CdLayout,
    /// The CD Layout is the view shown.
    pub show: bool,
    pub message: Option<String>,
    export_dir: String,
}

impl CdView {
    fn add_file(&mut self, path: &Path, sessions: &Path) -> Result<usize, CdError> {
        let opts = OpenOptions { sessions_root: Some(sessions.to_path_buf()), ..OpenOptions::default() };
        let state =
            wavcraft_core::io::open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).map_err(|e| CdError(format!("{}: {e}", path.display())))?;
        let name = path.file_stem().map_or_else(|| "track".to_string(), |n| n.to_string_lossy().into_owned());
        Ok(self.layout.add(Arc::new(state), &name))
    }

    fn export(&mut self, dir: &Path) -> Result<String, CdError> {
        let r = self.layout.export(dir, "disc", &mut |_| {}, &AtomicBool::new(false))?;
        Ok(format!("exported {} ({} CD frames) and {}", r.wav.display(), r.total_frames, r.cue.display()))
    }
}
