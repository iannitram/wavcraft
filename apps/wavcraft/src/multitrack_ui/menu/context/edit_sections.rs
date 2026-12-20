//! Edit-oriented context submenus: Ripple Delete, Select, Groups, Stretch, and Remix.

use egui::Ui;
use wavcraft_core::multitrack::AudioType;

use super::widgets::{check, item, later, sub};
use crate::multitrack_ui::menu::types::{ClipFacts, MenuState, MtCmd, RippleScope};

/// Render the Ripple Delete submenu.
pub(super) fn ripple_menu(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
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

/// Render the Select submenu.
pub(super) fn select_menu(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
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

/// Render the Groups submenu.
pub(super) fn groups_menu(ui: &mut Ui, st: &MenuState, focus: Option<&ClipFacts>, out: &mut Option<MtCmd>) {
    sub(ui, true, "Groups", |ui| {
        item(ui, st.selected_clips >= 2, "Group Clips", "Ctrl+G", MtCmd::GroupClips, out);
        check(ui, st.any_groups || st.groups_suspended, st.groups_suspended, "Suspend Groups", "Ctrl+Shift+G", MtCmd::SuspendGroups, out);
        item(ui, focus.is_some_and(|f| f.grouped), "Remove Focus Clip from Group", "", MtCmd::RemoveFromGroup, out);
        item(ui, st.selected_grouped, "Ungroup Selected Clips", "", MtCmd::Ungroup, out);
    });
}

/// Render the Stretch and Remix submenus.
pub(super) fn stretch_and_remix(ui: &mut Ui, focus: Option<&ClipFacts>, out: &mut Option<MtCmd>) {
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
