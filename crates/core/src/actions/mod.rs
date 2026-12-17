//! The edit actions (task 07, first part): one table of ids and menu labels (the keys are in
//! [`crate::shortcuts`]), and an [`Editor`] that runs them on a document's [`crate::doc::history::History`] without a
//! window. The app's Edit menu, its keys and the control channel all run actions from here, and
//! so do the tests.
//!
//! Keys follow Adobe Audition's defaults and live in [`crate::shortcuts`].

mod catalog;
mod editor;
mod editor_edit;
mod editor_effects;
mod hud;
mod zero_crossing;

pub use catalog::{
    Action, ActionId, Kind, ONE_SHOT, TABLE, ZOOM_PRESET_ACTIONS, action, all_actions, by_name, clipboard_index, id_by_name, snap_flag,
    snap_flag_value, toggle_snap, zoom_preset_slot,
};
pub use editor::{CLIPBOARDS, Editor, Outcome, Repeat, RepeatDialog, SilenceDone};
pub use hud::{HUD_DB_PER_PX, HUD_MAX_DB, HUD_MIN_DB, hud_drag_gain_db, hud_visible};
pub use zero_crossing::{Toward, ZERO_CROSSING_REACH_MS, zero_crossing};

#[cfg(test)]
mod episode_check_tests {
    use super::*;
    use crate::doc::history::History;
    use crate::doc::{Channel, DocState, Piece, SourceFormat};
    use crate::store::{Store, StoreOptions};

    /// An editor over a mono document of `frames` frames, in a temp store removed afterwards.
    fn with_editor(label: &str, frames: usize, check: impl FnOnce(&Editor)) {
        let dir = std::env::temp_dir().join(format!("wavcraft-actions-k14-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::create_with(&dir, StoreOptions::default()).unwrap();
        let channel =
            if frames == 0 { Channel::new() } else { Channel::from_pieces([Piece::whole(store.append(&vec![0.25; frames]).unwrap()).unwrap()]) };
        let doc = DocState::new(store, vec![channel], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap();
        check(&Editor::new(History::new(doc, u64::MAX)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn episode_check_is_in_the_table() {
        let a = by_name("check.run").unwrap();
        assert_eq!(a.id, ActionId::EpisodeCheck);
        assert_eq!(a.menu, "Run Episode Check");
        with_editor("empty", 0, |e| assert!(!e.enabled(ActionId::EpisodeCheck, &(0..0)), "enabled on an empty document"));
        with_editor("one", 1, |e| assert!(e.enabled(ActionId::EpisodeCheck, &(0..0)), "disabled on a 1-frame document"));
    }

    #[test]
    fn check_next_and_prev_are_in_the_table() {
        let next = by_name("check.next").unwrap();
        assert_eq!(next.id, ActionId::CheckNext);
        assert_eq!(next.menu, "Next Finding");
        let prev = by_name("check.prev").unwrap();
        assert_eq!(prev.id, ActionId::CheckPrev);
        assert_eq!(prev.menu, "Previous Finding");
        with_editor("empty-nav", 0, |e| {
            assert!(!e.enabled(ActionId::CheckNext, &(0..0)));
            assert!(!e.enabled(ActionId::CheckPrev, &(0..0)));
        });
        with_editor("one-nav", 1, |e| {
            assert!(e.enabled(ActionId::CheckNext, &(0..0)));
            assert!(e.enabled(ActionId::CheckPrev, &(0..0)));
        });
    }

    #[test]
    fn transcript_run_is_in_the_table() {
        let a = by_name("transcript.run").unwrap();
        assert_eq!(a.id, ActionId::TranscriptRun);
        assert_eq!(a.menu, "Transcribe");
        with_editor("transcript-empty", 0, |e| assert!(!e.enabled(ActionId::TranscriptRun, &(0..0)), "enabled on an empty document"));
        with_editor("transcript-one", 1, |e| assert!(e.enabled(ActionId::TranscriptRun, &(0..0)), "disabled on a 1-frame document"));
    }

    // Catches: missing transcript actions in the table, mismatched ActionId, or incorrect menu text.
    #[test]
    fn transcript_actions_are_in_the_table() {
        let expected = [
            ("transcript.find", ActionId::TranscriptFind, "Find in Transcript"),
            ("transcript.find_next", ActionId::TranscriptFindNext, "Next Match"),
            ("transcript.find_prev", ActionId::TranscriptFindPrev, "Previous Match"),
            ("transcript.export_text", ActionId::TranscriptExportText, "Transcript as Text"),
            ("transcript.export_srt", ActionId::TranscriptExportSrt, "Transcript as SRT"),
        ];
        for (name, id, menu) in expected {
            let a = by_name(name).unwrap();
            assert_eq!(a.id, id);
            assert_eq!(a.menu, menu);
            with_editor("transcript-act-empty", 0, |e| assert!(!e.enabled(id, &(0..0)), "enabled on an empty document"));
            with_editor("transcript-act-one", 1, |e| assert!(e.enabled(id, &(0..0)), "disabled on a 1-frame document"));
        }
    }
}
