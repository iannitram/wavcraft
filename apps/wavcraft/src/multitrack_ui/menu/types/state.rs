//! Multitrack menu state snapshots, open-file entries, clip fact summaries, and range helpers.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use wavcraft_core::multitrack::soundcraft_model::time::Range;
use wavcraft_core::multitrack::soundcraft_model::{Clip, ClipId, Session};
use wavcraft_core::multitrack::{AudioType, ClipTempo, Multitrack};

/// One open or imported file offered in `Insert > Files` and drag-and-drop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenFileEntry {
    pub name: String,
    pub path: Option<PathBuf>,
    pub doc_idx: Option<usize>,
}

/// Complete Multitrack undo snapshot: session model plus side maps (audio types and clip tempo).
#[derive(Clone, PartialEq)]
pub(crate) struct MtSnapshot {
    pub session: Session,
    pub clip_types: HashMap<ClipId, AudioType>,
    pub tempo_meta: BTreeMap<ClipId, ClipTempo>,
}

impl MtSnapshot {
    /// Capture the current multitrack session model along with its audio-type and tempo side maps.
    pub fn capture(mt: &Multitrack) -> Self {
        let (clip_types, tempo_meta) = mt.snapshot_extras();
        Self { session: mt.session.clone(), clip_types, tempo_meta }
    }

    /// Return `true` if this snapshot matches the multitrack session and side maps exactly.
    pub fn matches(&self, mt: &Multitrack) -> bool {
        let (ct, tm) = mt.snapshot_extras();
        self.session == mt.session && self.clip_types == ct && self.tempo_meta == tm
    }
}

/// What the menus need to know to grey out what does not apply.
#[derive(Clone, Debug, Default)]
pub(crate) struct MenuState {
    pub clipboard: bool,
    pub time_selection: bool,
    pub selected_clips: usize,
    pub selected_audio_same_track: bool,
    pub selected_grouped: bool,
    pub any_groups: bool,
    pub groups_suspended: bool,
    pub track: bool,
    pub track_clips: bool,
    pub any_clips: bool,
    pub under_playhead: bool,
    pub doc_name: Option<String>,
    pub open_files: Vec<OpenFileEntry>,
}

/// The clip a clip menu is about.
#[derive(Clone, Debug, Default)]
pub(crate) struct ClipFacts {
    pub audio: bool,
    pub muted: bool,
    pub locked: bool,
    pub looped: bool,
    pub stretched: bool,
    pub grouped: bool,
    pub playhead_inside: bool,
    pub selection_overlaps: bool,
}

/// The facts a clip menu needs about a clip, with the playhead and the time selection.
pub(crate) fn facts(c: &Clip, playhead: i64, sel: Range) -> ClipFacts {
    ClipFacts {
        audio: c.is_audio(),
        muted: c.muted,
        locked: c.time_locked,
        looped: c.loop_id.is_some(),
        stretched: (c.stretch - 1.0).abs() > 1e-4,
        grouped: c.group.is_some(),
        playhead_inside: c.start < playhead && c.end() > playhead,
        selection_overlaps: sel.end > sel.start && c.start < sel.end && c.end() > sel.start,
    }
}

/// Build an ordered `Range` from two sample positions regardless of argument order.
pub(in crate::multitrack_ui::menu) fn soundcraft_range(a: i64, b: i64) -> Range {
    Range::new(a.min(b), a.max(b))
}
