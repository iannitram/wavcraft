//! Context menu rendering for Multitrack lanes and clips.

use egui::Ui;
use wavcraft_core::multitrack::AudioType;
use wavcraft_core::multitrack::soundcraft_model::ChannelFormat;

use super::types::{ClipFacts, MenuState, MixScope, MtCmd, MtMarkerKind, RippleScope};

fn item(ui: &mut Ui, on: bool, label: &str, keys: &str, cmd: MtCmd, out: &mut Option<MtCmd>) {
    let mut b = egui::Button::new(label);
    if !keys.is_empty() {
        b = b.shortcut_text(keys);
    }
    if ui.add_enabled(on, b).clicked() {
        *out = Some(cmd);
        ui.close();
    }
}

fn check(ui: &mut Ui, on: bool, checked: bool, label: &str, keys: &str, cmd: MtCmd, out: &mut Option<MtCmd>) {
    let text = if checked { format!("\u{2714} {label}") } else { label.to_string() };
    item(ui, on, &text, keys, cmd, out);
}

/// An item WavCraft does not have yet: shown, greyed out.
fn later(ui: &mut Ui, label: &str, keys: &str) {
    let mut b = egui::Button::new(label);
    if !keys.is_empty() {
        b = b.shortcut_text(keys);
    }
    ui.add_enabled(false, b).on_disabled_hover_text("Not in WavCraft yet");
}

fn sub(ui: &mut Ui, on: bool, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_enabled_ui(on, |ui| {
        ui.menu_button(label, add);
    });
}

fn ripple_menu(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
    sub(ui, true, "Ripple Delete", |ui| {
        item(ui, st.selected_clips > 0, "Selected Clips", "Shift+Backspace", MtCmd::RippleClips, out);
        item(
            ui,
            st.time_selection && st.selected_clips > 0,
            "Time Selection in Selected Clips",
            "Alt+Backspace",
            MtCmd::RippleTime(RippleScope::SelectedClips),
            out,
        );
        item(ui, st.time_selection, "Time Selection in All Tracks", "Ctrl+Shift+Backspace", MtCmd::RippleTime(RippleScope::AllTracks), out);
        item(ui, st.time_selection && st.track, "Time Selection in Selected Track", "", MtCmd::RippleTime(RippleScope::SelectedTrack), out);
    });
}

fn select_menu(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
    sub(ui, true, "Select", |ui| {
        item(ui, st.any_clips, "Select All", "Ctrl+A", MtCmd::SelectAll, out);
        item(ui, st.selected_clips > 0, "Deselect All", "Ctrl+Shift+A", MtCmd::DeselectAll, out);
        ui.separator();
        item(ui, st.track_clips, "All Clips in Track", "", MtCmd::AllClipsInTrack, out);
        item(ui, st.track_clips, "Next Clip in Selected Track", ".", MtCmd::NextClipInTrack, out);
        item(ui, st.track_clips, "Clips to End of Track", "Ctrl+Alt+T", MtCmd::ClipsToEndOfTrack, out);
        ui.separator();
        item(ui, st.any_clips, "Clips to Start of Session", "", MtCmd::ClipsToStartOfSession, out);
        item(ui, st.any_clips, "Clips to End of Session", "", MtCmd::ClipsToEndOfSession, out);
        ui.separator();
        sub(ui, st.any_clips, "Clips of Audio Type", |ui| {
            for t in AudioType::ALL {
                item(ui, true, t.label(), "", MtCmd::ClipsOfType(t), out);
            }
        });
        ui.separator();
        item(ui, true, "Select Current View Time", "", MtCmd::SelectViewTime, out);
        item(ui, true, "Select All Time", "", MtCmd::SelectAllTime, out);
        item(ui, st.selected_clips > 0, "Select Time around Selected Clips", "", MtCmd::SelectAroundClips, out);
        item(ui, st.time_selection, "Clear Time Selection", "G", MtCmd::ClearTimeSelection, out);
    });
}

fn groups_menu(ui: &mut Ui, st: &MenuState, focus: Option<&ClipFacts>, out: &mut Option<MtCmd>) {
    sub(ui, true, "Groups", |ui| {
        item(ui, st.selected_clips >= 2, "Group Clips", "Ctrl+G", MtCmd::GroupClips, out);
        check(ui, st.any_groups || st.groups_suspended, st.groups_suspended, "Suspend Groups", "Ctrl+Shift+G", MtCmd::SuspendGroups, out);
        item(ui, focus.is_some_and(|f| f.grouped), "Remove Focus Clip from Group", "", MtCmd::RemoveFromGroup, out);
        item(ui, st.selected_grouped, "Ungroup Selected Clips", "", MtCmd::Ungroup, out);
    });
}

fn stretch_and_remix(ui: &mut Ui, focus: Option<&ClipFacts>, out: &mut Option<MtCmd>) {
    let audio = focus.is_none_or(|f| f.audio);
    let stretched = focus.is_some_and(|f| f.stretched);
    sub(ui, true, "Stretch", |ui| {
        sub(ui, audio, "Stretch Mode", |ui| {
            check(ui, audio, !stretched, "Off", "", MtCmd::StretchMode(false), out);
            check(ui, audio, stretched, "Realtime (Vari-Speed)", "", MtCmd::StretchMode(true), out);
        });
        item(ui, audio, "Stretch Properties...", "", MtCmd::StretchProperties, out);
    });
    sub(ui, true, "Remix", |ui| {
        later(ui, "Enable Remix", "");
        later(ui, "Split Remixed Clip into Segments", "");
        later(ui, "Revert Remix", "");
    });
}

fn track_menu(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
    sub(ui, true, "Track", |ui| {
        item(ui, true, "Add Mono Audio Track", "", MtCmd::AddTrack(ChannelFormat::Mono), out);
        item(ui, true, "Add Stereo Audio Track", "Alt+A", MtCmd::AddTrack(ChannelFormat::Stereo), out);
        item(ui, true, "Add 5.1 Audio Track", "", MtCmd::AddTrack(ChannelFormat::Surround51), out);
        ui.separator();
        item(ui, true, "Add Mono Bus Track", "", MtCmd::AddBus(ChannelFormat::Mono), out);
        item(ui, true, "Add Stereo Bus Track", "Alt+B", MtCmd::AddBus(ChannelFormat::Stereo), out);
        item(ui, true, "Add 5.1 Bus Track", "", MtCmd::AddBus(ChannelFormat::Surround51), out);
        ui.separator();
        item(ui, true, "Add Video Track", "", MtCmd::AddVideoTrack, out);
        ui.separator();
        item(ui, true, "Add Tracks...", "Shift+A", MtCmd::AddTracks, out);
        item(ui, true, "Delete Empty Tracks", "Shift+E", MtCmd::DeleteEmptyTracks, out);
        ui.separator();
        item(ui, st.track, "Delete Selected Track", "Ctrl+Backspace", MtCmd::DeleteSelectedTrack, out);
        item(ui, st.track, "Duplicate Selected Track", "Alt+D", MtCmd::DuplicateSelectedTrack, out);
    });
}

fn insert_menu(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
    sub(ui, true, "Insert", |ui| {
        item(ui, st.track, "Silence...", "", MtCmd::InsertSilence, out);
        item(ui, true, "Files...", "", MtCmd::InsertFiles, out);
        if !st.open_files.is_empty() {
            ui.separator();
            for (idx, f) in st.open_files.iter().enumerate() {
                item(ui, true, &f.name, "", MtCmd::InsertOpenEntry(idx), out);
            }
        } else if let Some(name) = &st.doc_name {
            ui.separator();
            item(ui, true, name, "", MtCmd::InsertDocument, out);
        }
    });
}

fn marker_menu(ui: &mut Ui, out: &mut Option<MtCmd>) {
    sub(ui, true, "Marker", |ui| {
        item(ui, true, "Add Cue Marker", "M", MtCmd::AddMarker(MtMarkerKind::Cue), out);
        item(ui, true, "Add Subclip Marker", "", MtCmd::AddMarker(MtMarkerKind::Subclip), out);
        item(ui, true, "Add CD Track Marker", "Shift+M", MtCmd::AddMarker(MtMarkerKind::CdTrack), out);
        item(ui, true, "Add Cart Timer Marker", "", MtCmd::AddMarker(MtMarkerKind::CartTimer), out);
    });
}

fn mixdown_menus(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
    sub(ui, true, "Mixdown Session to New File", |ui| {
        item(ui, st.time_selection && st.any_clips, "Time Selection", "", MtCmd::Mixdown(MixScope::TimeSelection), out);
        item(ui, st.any_clips, "Entire Session", "", MtCmd::Mixdown(MixScope::EntireSession), out);
        item(ui, st.selected_clips > 0, "Selected Clips", "", MtCmd::Mixdown(MixScope::SelectedClips), out);
    });
    sub(ui, true, "Export Mixdown", |ui| {
        item(ui, st.time_selection && st.any_clips, "Time Selection...", "", MtCmd::ExportMixdown(MixScope::TimeSelection), out);
        item(ui, st.any_clips, "Entire Session...", "", MtCmd::ExportMixdown(MixScope::EntireSession), out);
        item(ui, st.selected_clips > 0, "Selected Clips...", "Ctrl+M", MtCmd::ExportMixdown(MixScope::SelectedClips), out);
    });
}

fn bounce_menu(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
    sub(ui, true, "Bounce To New Track", |ui| {
        item(ui, st.track_clips, "Selected Track", "", MtCmd::Bounce(MixScope::SelectedTrack), out);
        item(ui, st.time_selection && st.any_clips, "Time Selection", "", MtCmd::Bounce(MixScope::TimeSelection), out);
        item(
            ui,
            st.time_selection && st.selected_clips > 0,
            "Selected Clips in Time Selection",
            "",
            MtCmd::Bounce(MixScope::SelectedClipsInTimeSelection),
            out,
        );
        item(ui, st.selected_clips > 0, "Selected Clips Only", "", MtCmd::Bounce(MixScope::SelectedClips), out);
    });
}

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
