//! The multitrack session file (f117, roadmap C075). It is the SoundCraft model's own session
//! JSON (`Session::to_json`, `format_version` included), so no format is invented here; WavCraft's
//! extension for it is [`EXTENSION`].
//!
//! What the file holds: tracks, clips (positions, lengths, gains, fades), track settings, and for
//! each source its file path. A path is stored **relative to the session file** (with `/`) when
//! the source lies at most [`MAX_UPS`] folders away from it, otherwise absolute, so a folder
//! holding a session and its media can be moved or synced to another machine. Audio that has no
//! file behind it (a clip made from an open document, or whose file has since gone) is written
//! beside the session, in `<name>-media/`, as WAV, so a save never loses audio.
//!
//! **Safety** is the WAV save's ([`crate::save::write_file_atomic`]): an exclusive temporary
//! file, owner-only on Unix, synced before the rename; a failed save leaves the old file.
//!
//! **Opening never fails because media is missing.** A source whose file cannot be found, read,
//! or that no longer matches what was saved opens *offline* (its clips stay, with no audio), and
//! the open reports one message per such file.

mod open;
mod paths;
mod save;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use soundcraft_model::SourceId;

use crate::multitrack::{MtError, Multitrack};

pub use paths::{relative_path, resolve_path};

/// WavCraft's session file extension (not shared with any other program's).
pub const EXTENSION: &str = "wcsession";
/// Sources further than this many folders up from the session file are stored absolute.
pub const MAX_UPS: usize = 3;
/// The largest session file read: 64 MiB.
pub const MAX_SESSION_FILE_BYTES: u64 = 64 * 1024 * 1024;

fn err<T>(s: impl Into<String>) -> Result<T, MtError> {
    Err(MtError(s.into()))
}

/// What a save did.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveReport {
    pub path: PathBuf,
    /// Sources written into the media folder because no file was behind them.
    pub exported: usize,
    /// Sources with no audio and no file (offline): kept by path only.
    pub offline: usize,
}

impl Multitrack {
    /// Source ids with no audio loaded (their file was missing or did not match).
    pub fn offline_sources(&self) -> Vec<SourceId> {
        self.session.sources.iter().map(|s| s.id).filter(|id| !self.session.pool.contains(*id)).collect()
    }

    /// Whether the clip's source is offline.
    pub fn clip_offline(&self, clip: &soundcraft_model::Clip) -> bool {
        clip.source().is_some_and(|s| !self.session.pool.contains(s))
    }
}
