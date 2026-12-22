//! The headless backend: `wavcraft-core` in this process, with no window. Each request is
//! answered by the same core calls the window makes (`io::open`, `Editor::run`,
//! `Editor::run_effect`, and the window's save calls: `save_wav_with`, `save_format_with`, `save_vorbis`), so a script's edits come out the same either way.

mod execute;
mod io;

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use wavcraft_core::DocState;
use wavcraft_core::actions::Editor;
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::mp3_options::MP3_DEFAULT_BITRATE;
use wavcraft_core::save::{KeptType, VORBIS_DEFAULT_QUALITY};
use wavcraft_core::transcript::Transcript;

use crate::script;

/// The open document and its editing state.
pub(super) struct Session {
    pub(super) editor: Editor,
    pub(super) selection: Range<u64>,
    /// The file a `SAVE` with no path writes: the one opened, then the last one saved to.
    pub(super) path: PathBuf,
    /// The sample type that file was last saved with, for a `SAVE` that names none.
    pub(super) kept: Option<KeptType>,
    /// "Include markers and other metadata" for this document (`SAVE meta=`, sticky as in the
    /// window; each document starts with it on, the settings' default).
    pub(super) include_meta: bool,
}

/// Runs requests on `wavcraft-core` directly. `sessions_root` is where the document's session
/// store is made (the window uses the system cache; a script or test passes its own folder).
pub struct Headless {
    pub(super) sessions_root: PathBuf,
    pub(super) crossfades: Crossfades,
    pub(super) session: Option<Session>,
    /// The Ogg Vorbis quality a save uses (`SAVE quality=` sets it for later saves too, as the
    /// window's does).
    pub(super) vorbis_quality: f32,
    /// The MP3 bit rate in kbps a save uses (`SAVE bitrate=` sets it for later saves too, as the
    /// window's does).
    pub(super) mp3_bitrate: u32,
    /// Whether an MP3 save mixes down to mono (`SAVE channels=1` sets it for later saves too).
    pub(super) mp3_mono: bool,
}

impl Headless {
    /// With the window's default edit crossfades (what Preferences > Data starts with).
    pub fn new(sessions_root: impl Into<PathBuf>) -> Headless {
        Headless::with_crossfades(sessions_root, Crossfades::default())
    }

    /// With other edit crossfades; `Crossfades::NONE` makes every splice exact.
    pub fn with_crossfades(sessions_root: impl Into<PathBuf>, crossfades: Crossfades) -> Headless {
        Headless {
            sessions_root: sessions_root.into(),
            crossfades,
            session: None,
            vorbis_quality: VORBIS_DEFAULT_QUALITY,
            mp3_bitrate: MP3_DEFAULT_BITRATE,
            mp3_mono: false,
        }
    }

    /// The open document's state, if one is open.
    pub fn document(&self) -> Option<&DocState> {
        self.session.as_ref().map(|s| &**s.editor.history.current())
    }

    /// How many history steps the open document has (the Open step counts), 0 with no file.
    pub fn step_count(&self) -> usize {
        self.session.as_ref().map_or(0, |s| s.editor.history.steps().len())
    }

    /// Read-only access to the open document's [`History`].
    pub fn history(&self) -> Option<&History> {
        self.session.as_ref().map(|s| &s.editor.history)
    }

    /// Set the open document's history disk cap (takes effect at the next push).
    pub fn set_history_cap(&mut self, cap_disk_bytes: u64) -> Result<(), String> {
        let s = self.session()?;
        s.editor.history.set_cap_disk_bytes(cap_disk_bytes);
        Ok(())
    }

    /// Attach or clear the open document's transcript as a history step.
    pub fn set_transcript(&mut self, transcript: Option<Arc<Transcript>>) -> Result<(), String> {
        let s = self.session()?;
        s.editor.history.push_transcript("Transcribe", transcript);
        Ok(())
    }

    /// Run a script text (`script::run`) as one undo step labelled "Run Script". On success the
    /// steps it made are squashed into that one step, and the selection it left stays. On a
    /// refused line nothing is kept: the starting step and selection come back, and the steps
    /// the script made go. The error is `line N: reason`.
    pub fn run_script(&mut self, text: &str) -> Result<(), String> {
        let s = self.session()?;
        let anchor = s.editor.history.anchor();
        let start_selection = s.selection.clone();
        let result = script::run(self, text);
        let s = self.session()?;
        match result {
            Ok(()) => {
                // None means the script made no step; nothing to squash.
                let _ = s.editor.history.squash_since_anchor(&anchor, "Run Script");
                Ok(())
            }
            Err(why) => {
                s.editor.history.rollback_to(&anchor);
                s.selection = start_selection;
                Err(why)
            }
        }
    }

    pub(super) fn session(&mut self) -> Result<&mut Session, String> {
        self.session.as_mut().ok_or_else(|| "no file is open".to_string())
    }
}
