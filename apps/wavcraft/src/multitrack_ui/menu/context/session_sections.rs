//! Session-oriented context submenus: Track, Insert, Marker, Mixdown, and Bounce.

use egui::Ui;
use wavcraft_core::multitrack::soundcraft_model::ChannelFormat;

use super::widgets::{item, sub};
use crate::multitrack_ui::menu::types::{MenuState, MixScope, MtCmd, MtMarkerKind};

/// Render the Track submenu.
pub(super) fn track_menu(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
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

/// Render the Insert submenu.
pub(super) fn insert_menu(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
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

/// Render the Marker submenu.
pub(super) fn marker_menu(ui: &mut Ui, out: &mut Option<MtCmd>) {
    sub(ui, true, "Marker", |ui| {
        item(ui, true, "Add Cue Marker", "M", MtCmd::AddMarker(MtMarkerKind::Cue), out);
        item(ui, true, "Add Subclip Marker", "", MtCmd::AddMarker(MtMarkerKind::Subclip), out);
        item(ui, true, "Add CD Track Marker", "Shift+M", MtCmd::AddMarker(MtMarkerKind::CdTrack), out);
        item(ui, true, "Add Cart Timer Marker", "", MtCmd::AddMarker(MtMarkerKind::CartTimer), out);
    });
}

/// Render the Mixdown Session to New File and Export Mixdown submenus.
pub(super) fn mixdown_menus(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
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

/// Render the Bounce To New Track submenu.
pub(super) fn bounce_menu(ui: &mut Ui, st: &MenuState, out: &mut Option<MtCmd>) {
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
