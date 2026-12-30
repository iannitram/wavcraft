//! Playback scrub/hold states, mic check dialogs, and background worker handles.

use crate::app::*;

/// Dragging the playhead along the ruler (task f36): the drag asks for grains, the window plays them.
#[derive(Default)]
pub(in crate::app) struct ScrubState {
    pub(in crate::app) tracker: DragTracker,
    /// The drag is going on.
    pub(in crate::app) dragging: bool,
    /// The latest frame the drag asked for and the window has not played yet.
    pub(in crate::app) pending: Option<usize>,
    /// The drag ended; the window finishes it.
    pub(in crate::app) ended: bool,
    /// Where the playhead is while scrubbing (and after, until something else moves it).
    pub(in crate::app) pos: Option<usize>,
    /// The speed of the latest grain (signed).
    pub(in crate::app) speed: f64,
}

/// A Rewind or Fast Forward button held down.
#[derive(Default)]
pub(in crate::app) struct Hold {
    pub(in crate::app) since: Option<f64>,
    pub(in crate::app) engaged: bool,
    /// The release that ended a shuttle also clicks; that click is not a step.
    pub(in crate::app) suppress_click: bool,
    /// K+J / K+L came from the control channel and lasts until `KEYJKL up`.
    pub(in crate::app) ctl_nudge: bool,
}

/// A mic check listening (f56): the window answers when the time is up.
pub(in crate::app) struct MicCheck {
    pub(in crate::app) started: std::time::Instant,
    pub(in crate::app) secs: f32,
    /// The control channel's `MICCHECK` waiting for the numbers.
    pub(in crate::app) reply: Option<std::sync::mpsc::Sender<String>>,
}

/// The mic check dialog (Window > Mic Check...).
pub(in crate::app) struct MicDialog {
    /// Seconds to listen, as typed.
    pub(in crate::app) secs: f32,
    /// The last run: what was heard and the source it came from.
    pub(in crate::app) result: Option<(InputStats, String)>,
}

/// A file being opened on a worker thread.
pub(in crate::app) struct Opening {
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) result: Receiver<Result<Document, String>>,
    /// Set to stop it (another file was opened meanwhile).
    pub(in crate::app) cancel: Arc<AtomicBool>,
    /// How far the streaming has got, in thousandths.
    pub(in crate::app) progress: Arc<AtomicU32>,
    /// Made here (a mixdown), not read from a file: it opens unsaved.
    pub(in crate::app) fresh: bool,
    /// When it started, for the last operation's time (A327).
    pub(in crate::app) started: Instant,
}

/// A background edit (roadmap B003) running on a worker thread: the window's thread pushes the
/// undo step when it finishes.
pub(in crate::app) struct Running {
    pub(in crate::app) job: jobs::Job,
    /// Set for a `CHECK fix` job (K4.8): what `finish_job` does with the list when the step lands.
    pub(in crate::app) fix: Option<check_fix::PendingFix>,
}

/// What a shown size estimate was worked out for: the choice and the document step.
pub(in crate::app) type SizeKey = (SaveFormat, SampleType, AiffKind, usize, u32, bool);

/// A file being streamed into the open document's session store for Insert > Audio from File.
pub(in crate::app) struct Inserting {
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) result: Receiver<Result<DocState, String>>,
    pub(in crate::app) cancel: Arc<AtomicBool>,
    pub(in crate::app) progress: Arc<AtomicU32>,
    /// The document it belongs to ([`WaveApp::doc_id`] when it started): a result that arrives
    /// after another file was opened is dropped.
    pub(in crate::app) doc_id: u64,
}

/// Extract Channels or Export Range Markers running on a worker thread (f79). The document is
/// not changed; the files are new ones beside it or in the chosen folder.
pub(in crate::app) struct BatchWrite {
    pub(in crate::app) what: &'static str,
    pub(in crate::app) result: Receiver<Result<Vec<PathBuf>, String>>,
    pub(in crate::app) progress: Arc<AtomicU32>,
}

/// A finished take being brought into the document on a worker thread (C026, C027, C030): the
/// take is opened from its own file by the normal streamed open, then one edit is built from it.
pub(in crate::app) struct Integrating {
    pub(in crate::app) result: Receiver<Result<wavcraft_core::Edit, String>>,
    pub(in crate::app) base: Arc<DocState>,
    pub(in crate::app) doc_id: u64,
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) plan: RecPlan,
}

/// A new document being made from a clip on a worker thread (Copy to New, Paste to New).
pub(in crate::app) struct Making {
    pub(in crate::app) what: &'static str,
    pub(in crate::app) result: Receiver<Result<DocState, String>>,
    pub(in crate::app) progress: Arc<AtomicU32>,
}
