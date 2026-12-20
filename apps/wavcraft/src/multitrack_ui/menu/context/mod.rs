//! Context menu rendering for Multitrack lanes and clips.

mod edit_sections;
mod session_sections;
mod widgets;

use egui::Ui;

use crate::multitrack_ui::menu::types::{ClipFacts, MenuState, MtCmd};

use edit_sections::{groups_menu, ripple_menu, select_menu, stretch_and_remix};
use session_sections::{bounce_menu, insert_menu, marker_menu, mixdown_menus, track_menu};
use widgets::{check, item, later, sub};

/// The menu of an empty stretch of a track lane (Audition's, with Stretch, Remix and Clip
/// Properties while clips are selected).
pub(crate) fn lane_menu(ui: &mut Ui, st: &MenuState) -> Option<MtCmd> {
    let mut out = None;
    let o = &mut out;
    item(ui, st.clipboard, "Paste", "Ctrl+V", MtCmd::Paste, o);
    ripple_menu(ui, st, o);
    ui.separator();
    select_menu(ui, st, o);
    ui.separator();
    groups_menu(ui, st, None, o);
    if st.selected_clips > 0 {
        stretch_and_remix(ui, None, o);
    }
    ui.separator();
    track_menu(ui, st, o);
    ui.separator();
    insert_menu(ui, st, o);
    ui.separator();
    marker_menu(ui, o);
    ui.separator();
    mixdown_menus(ui, st, o);
    ui.separator();
    bounce_menu(ui, st, o);
    ui.separator();
    if st.selected_clips > 0 {
        item(ui, true, "Clip Properties...", "", MtCmd::ClipProperties, o);
    }
    item(ui, true, "Session Properties...", "", MtCmd::SessionProperties, o);
    out
}

/// The menu of a clip (Audition's clip menu; the clip is selected first).
pub(crate) fn clip_menu(ui: &mut Ui, st: &MenuState, c: &ClipFacts) -> Option<MtCmd> {
    let mut out = None;
    let o = &mut out;
    item(ui, c.audio, "Edit Source File", "", MtCmd::EditSource, o);
    ui.separator();
    item(ui, true, "Cut", "Ctrl+X", MtCmd::Cut, o);
    item(ui, true, "Copy", "Ctrl+C", MtCmd::Copy, o);
    item(ui, st.clipboard, "Paste", "Ctrl+V", MtCmd::Paste, o);
    item(ui, true, "Delete", "Delete", MtCmd::Delete, o);
    ripple_menu(ui, st, o);
    sub(ui, true, "Trim", |ui| {
        item(ui, c.selection_overlaps && !c.locked, "Trim to Time Selection", "Alt+T", MtCmd::TrimToSelection, o);
        item(ui, c.playhead_inside && !c.locked, "Trim In Point to Playhead", "", MtCmd::TrimInToPlayhead, o);
        item(ui, c.playhead_inside && !c.locked, "Trim Out Point to Playhead", "", MtCmd::TrimOutToPlayhead, o);
    });
    item(ui, true, "Bring Clip to Front", "", MtCmd::BringToFront, o);
    item(ui, true, "Send Clip to Back", "", MtCmd::SendToBack, o);
    item(ui, !c.locked, "Nudge Left", "Alt+Left", MtCmd::NudgeLeft, o);
    item(ui, !c.locked, "Nudge Right", "Alt+Right", MtCmd::NudgeRight, o);
    ui.separator();
    item(ui, c.playhead_inside, "Split", "Ctrl+K", MtCmd::Split, o);
    item(ui, st.under_playhead, "Split All Clips under Playhead", "Ctrl+Alt+Shift+K", MtCmd::SplitAll, o);
    item(ui, st.selected_audio_same_track, "Merge Clips", "", MtCmd::MergeClips, o);
    item(ui, c.audio, "Convert To Unique Copy", "", MtCmd::ConvertToUnique, o);
    item(ui, st.time_selection && c.selection_overlaps, "Silence Time Selection in Selected Clips", "", MtCmd::SilenceSelection, o);
    item(ui, c.audio, "Match Clip Loudness...", "", MtCmd::MatchClipLoudness, o);
    later(ui, "Automatic Speech Alignment...", "");
    ui.separator();
    item(ui, true, "Rename", "", MtCmd::InlineRename, o);
    item(ui, c.audio, "Clip Gain", "Shift+G", MtCmd::InlineClipGain, o);
    item(ui, true, "Clip/Group Color...", "", MtCmd::OpenClipColor, o);
    check(ui, true, c.locked, "Lock in Time", "", MtCmd::LockInTime, o);
    check(ui, c.audio, c.looped, "Loop", "", MtCmd::ToggleLoop, o);
    check(ui, true, c.muted, "Mute", "", MtCmd::Mute, o);
    ui.separator();
    item(ui, c.audio, "Reveal Clips In Files Panel", "", MtCmd::RevealInFiles, o);
    item(ui, c.audio, "Link Media...", "", MtCmd::LinkMedia, o);
    ui.separator();
    select_menu(ui, st, o);
    ui.separator();
    groups_menu(ui, st, Some(c), o);
    stretch_and_remix(ui, Some(c), o);
    ui.separator();
    track_menu(ui, st, o);
    ui.separator();
    insert_menu(ui, st, o);
    ui.separator();
    marker_menu(ui, o);
    ui.separator();
    mixdown_menus(ui, st, o);
    ui.separator();
    bounce_menu(ui, st, o);
    ui.separator();
    item(ui, true, "Clip Properties...", "", MtCmd::ClipProperties, o);
    item(ui, true, "Session Properties...", "", MtCmd::SessionProperties, o);
    out
}
