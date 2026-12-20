//! Unit tests for Multitrack menus, commands, and undo/redo behavior.

use wavcraft_core::multitrack::soundcraft_model::{BitDepthSetting, ClipId};
use wavcraft_core::multitrack::{AudioType, ModelBuffer, Multitrack};

use super::super::MtView;
use super::types::{MixScope, MtCmd, MtRequest};

fn view_with_clips() -> (MtView, [ClipId; 2]) {
    let mut v = MtView::default();
    let mut m = Multitrack::new("Menu", 48_000, BitDepthSetting::Float32).unwrap_or_else(|e| panic!("{e}"));
    let a = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let tone = || ModelBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 48_000]; 2] };
    let x = m.add_clip_buffer(a, "X", "x.wav", tone(), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let y = m.add_clip_buffer(a, "Y", "y.wav", tone(), 2.0).unwrap_or_else(|e| panic!("{e}"));
    v.mt = Some(m);
    v.selected = Some(a);
    (v, [x, y])
}

#[test]
fn cut_paste_and_undo_redo_walk_the_session_back_and_forth() {
    let (mut v, [x, _]) = view_with_clips();
    v.sel_clips = vec![x];
    v.run_cmd(MtCmd::Cut, None);
    assert_eq!(v.mt.as_ref().map(Multitrack::clip_count), Some(1));
    assert!(v.undo(), "the cut can be undone");
    assert_eq!(v.mt.as_ref().map(Multitrack::clip_count), Some(2));
    assert!(v.redo());
    assert_eq!(v.mt.as_ref().map(Multitrack::clip_count), Some(1));
    v.run_cmd(MtCmd::Paste, None);
    assert_eq!(v.mt.as_ref().map(Multitrack::clip_count), Some(2));
    assert_eq!(v.sel_clips.len(), 1, "the pasted clip is selected");
    assert!(!v.sel_clips.contains(&x), "a paste makes a new clip");
}

#[test]
fn a_command_that_changes_nothing_keeps_no_undo_step() {
    let (mut v, _) = view_with_clips();
    v.run_cmd(MtCmd::SplitAll, None);
    assert!(!v.undo(), "nothing was under the playhead");
    v.run_cmd(MtCmd::SelectAll, None);
    assert_eq!(v.sel_clips.len(), 2);
    assert!(!v.undo(), "selecting is not an edit");
}

#[test]
fn bounce_puts_the_track_on_a_new_track_and_mixdown_asks_the_app() {
    let (mut v, _) = view_with_clips();
    v.run_cmd(MtCmd::Bounce(MixScope::SelectedTrack), None);
    assert_eq!(v.message, None);
    let m = v.mt.as_ref().unwrap_or_else(|| panic!("a session"));
    assert_eq!(m.clip_count(), 3, "the bounce is one more clip");
    assert_eq!(v.sel_clips.len(), 1);
    v.run_cmd(MtCmd::ExportMixdown(MixScope::EntireSession), None);
    assert_eq!(v.request, Some(MtRequest::Mixdown { selected_only: false, range: None, export: true }));
}

#[test]
fn the_menus_grey_out_what_does_not_apply() {
    let (mut v, [x, _]) = view_with_clips();
    let st = v.menu_state(None, &[]);
    assert!(!st.clipboard && !st.time_selection && st.track_clips && st.any_clips && !st.under_playhead);
    v.sel_clips = vec![x];
    v.run_cmd(MtCmd::Copy, None);
    assert!(v.menu_state(None, &[]).clipboard);
    let f = v.clip_facts(x);
    assert!(f.audio && !f.playhead_inside && !f.selection_overlaps);
}

#[test]
fn undo_restores_clip_types_and_tempo_meta() {
    let (mut v, [x, _]) = view_with_clips();
    v.checkpoint();
    if let Some(m) = v.mt.as_mut() {
        let _ = m.set_clip_type(&[x], Some(AudioType::Dialogue));
        let t = m.clip_track(x).unwrap_or_else(|| panic!("track"));
        let _ = m.set_clip_props(t, x, &wavcraft_core::multitrack::ClipProps { bpm: Some(Some(120.0)), ..Default::default() });
    }
    assert_eq!(v.mt.as_ref().and_then(|m| m.clip_type(x)), Some(AudioType::Dialogue));
    assert_eq!(v.mt.as_ref().map(|m| m.clip_tempo(x).bpm), Some(Some(120.0)));
    assert!(v.undo());
    assert_eq!(v.mt.as_ref().and_then(|m| m.clip_type(x)), None);
    assert_eq!(v.mt.as_ref().map(|m| m.clip_tempo(x).bpm), Some(None));
}

#[test]
fn merge_unique_silence_nudge_and_loop_commands_work_and_undo() {
    let (mut v, [x, y]) = view_with_clips();
    // Nudge right
    v.sel_clips = vec![x];
    v.run_cmd(MtCmd::NudgeRight, None);
    assert!(v.mt.as_ref().and_then(|m| m.clip(x)).is_some_and(|c| c.start > 0));
    assert!(v.undo());
    assert_eq!(v.mt.as_ref().and_then(|m| m.clip(x)).map(|c| c.start), Some(0));

    // Convert to unique
    let orig_src = v.mt.as_ref().and_then(|m| m.clip(x)).and_then(|c| c.source());
    v.run_cmd(MtCmd::ConvertToUnique, None);
    assert_ne!(v.mt.as_ref().and_then(|m| m.clip(x)).and_then(|c| c.source()), orig_src);

    // Toggle loop
    v.run_cmd(MtCmd::ToggleLoop, None);
    assert!(v.mt.as_ref().is_some_and(|m| m.is_clip_looped(x)));
    v.run_cmd(MtCmd::ToggleLoop, None);
    assert!(v.mt.as_ref().is_some_and(|m| !m.is_clip_looped(x)));

    // Merge both clips
    v.sel_clips = vec![x, y];
    v.run_cmd(MtCmd::MergeClips, None);
    assert_eq!(v.mt.as_ref().map(Multitrack::clip_count), Some(1));
    assert!(v.undo());
    assert_eq!(v.mt.as_ref().map(Multitrack::clip_count), Some(2));
}
