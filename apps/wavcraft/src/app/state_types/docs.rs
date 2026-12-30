//! Open-append, new-audio, save-all, saving, and parked document slot types.

use crate::app::*;

/// Where Open Append puts the files.
pub(in crate::app) enum AppendTo {
    /// The end of the document that was current, if it still is at the step it was at.
    Current { doc_id: u64, base: Arc<DocState> },
    /// A new document.
    New,
}

/// Files being added to a document, or made into a new one, on a worker thread (f57).
pub(in crate::app) struct Appending {
    pub(in crate::app) to: AppendTo,
    pub(in crate::app) paths: usize,
    pub(in crate::app) result: Receiver<Appended>,
    pub(in crate::app) progress: Arc<AtomicU32>,
    pub(in crate::app) cancel: Arc<AtomicBool>,
}

/// What the Open Append worker found.
pub(in crate::app) enum Appended {
    Current(AppendReport),
    New(NewReport),
}

/// File > New > Audio File…: the values in the dialog while it is up.
pub(in crate::app) struct NewAudio {
    pub(in crate::app) rate: u32,
    pub(in crate::app) channels: usize,
    pub(in crate::app) bits: u8,
}

impl Default for NewAudio {
    /// Return the default 48 kHz stereo 32-bit float dialog settings.
    fn default() -> Self {
        NewAudio { rate: 48_000, channels: 2, bits: 32 }
    }
}

/// The sample type a bit depth in the dialog (or `bits=` of `NEWDOC`) means.
pub(in crate::app) fn sample_format_for_bits(bits: u8) -> Option<SampleFormat> {
    match bits {
        16 => Some(SampleFormat::Int16),
        24 => Some(SampleFormat::Int24),
        32 => Some(SampleFormat::Float32),
        _ => None,
    }
}

/// File > Save All, working through the unsaved documents one save at a time.
pub(in crate::app) struct SaveAllRun {
    /// `doc_id`s still to save.
    pub(in crate::app) queue: Vec<u64>,
    /// May open a Save As dialog for a document with no file (the menu); a script's run skips it.
    pub(in crate::app) interactive: bool,
    /// The document that was current when it started: made current again at the end.
    pub(in crate::app) back_to: u64,
    /// Documents it could not save without a dialog.
    pub(in crate::app) skipped: usize,
}

/// A save running on a worker thread.
pub(in crate::app) struct Saving {
    pub(in crate::app) path: PathBuf,
    /// The step being saved: it becomes the saved state when the save succeeds.
    pub(in crate::app) state: Arc<DocState>,
    pub(in crate::app) ty: SampleType,
    /// The Save As dither choice it uses, kept with the type for later saves of the same file.
    pub(in crate::app) dither: Option<DitherSettings>,
    pub(in crate::app) format: SaveFormat,
    pub(in crate::app) aiff: AiffKind,
    /// Wave64, CAF or AU (f91) when the file is one of those: `format` is then WAV and unused.
    pub(in crate::app) container: Option<Container>,
    pub(in crate::app) result: Receiver<Result<(), SaveError>>,
    pub(in crate::app) progress: Arc<AtomicU32>,
    /// Set by Cancel (status bar, `SAVE_CANCEL`) to stop a WAV save of the whole file: the temporary
    /// file is removed and the target stays as it was. `None` for the other formats and copies.
    pub(in crate::app) cancel: Option<Arc<AtomicBool>>,
    /// Close the window once it is saved (Save from the close prompt).
    pub(in crate::app) then_close: bool,
    /// Which open document it saves ([`WaveApp::doc_id`] when it started): a save that finishes
    /// after another file was opened must not give that file its path (Codex review CX-W1).
    pub(in crate::app) doc_id: u64,
    /// A copy (Save Selection As, Export): the document keeps its own path and unsaved mark.
    pub(in crate::app) copy: Option<&'static str>,
    /// When it started, for the last operation's time (A327).
    pub(in crate::app) started: Instant,
}

/// An open document that is not the current one: the per-document fields of [`WaveApp`], parked
/// until it is switched to (the current document's own live in the window's fields).
pub(in crate::app) struct DocSlot {
    pub(in crate::app) doc: Option<Document>,
    pub(in crate::app) editor: Option<Editor>,
    pub(in crate::app) doc_path: PathBuf,
    pub(in crate::app) kept_type: Option<KeptType>,
    pub(in crate::app) doc_id: u64,
    pub(in crate::app) saved: Option<Arc<DocState>>,
    pub(in crate::app) view: Viewport,
    pub(in crate::app) selection: Selection,
    pub(in crate::app) rebuilding: Option<Receiver<Result<Document, OpenError>>>,
    pub(in crate::app) tempo: Tempo,
    pub(in crate::app) include_meta: bool,
}

/// Whether `editor`'s current step differs from `saved`, the one on disk.
pub(in crate::app) fn is_unsaved(editor: &Option<Editor>, saved: &Option<Arc<DocState>>) -> bool {
    match (editor, saved) {
        (Some(e), Some(saved)) => !Arc::ptr_eq(e.history.current(), saved),
        (Some(_), None) => true,
        _ => false,
    }
}

/// Whether a finished save may close its document: only when the open step is still the one that
/// was saved (`current` is the editor's step, `None` when no document is open). An edit that landed
/// while the save ran leaves a different step, so the document stays open.
pub(in crate::app) fn closes_after_save(current: Option<&Arc<DocState>>, saved: &Arc<DocState>) -> bool {
    current.is_none_or(|c| Arc::ptr_eq(c, saved))
}
