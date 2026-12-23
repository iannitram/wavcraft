//! The View menu's command rows: in groups, with the ones that hold a state drawn as such.

use wavcraft_core::ChannelLayout;
use wavcraft_core::actions::{ActionId, TABLE};
use wavcraft_core::i18n::tr;
use wavcraft_core::settings::Face;
use wavcraft_core::shortcuts::Command;

use super::WaveApp;
use crate::menu_edges::Edged;

/// The groups in menu order, each the prefixes of its action names.
const GROUPS: [&[&str]; 5] = [
    &["view.cursor", "view.playhead."],
    &["view.zoom"],
    &["view.spectral.toggle", "view.channels."],
    &["tool."],
    &["view.gotoTime", "view.editTempo", "view.snap_frames."],
];

/// Whether the action `name` belongs to the group. The Zoom to Time slots have their own submenu.
fn in_group(group: &[&str], name: &str) -> bool {
    !name.starts_with("view.zoom.preset.") && group.iter().any(|p| name.starts_with(p))
}

impl WaveApp {
    /// Draw the rows and answer the one clicked. Spectral resolution and scale are in their
    /// submenus, the synchronise switches are tick boxes further down.
    pub(super) fn view_command_rows(&self, ui: &mut egui::Ui) -> Option<ActionId> {
        let (sel, mac) = (self.selection_range(), cfg!(target_os = "macos"));
        let mut chosen = None;
        for (n, group) in GROUPS.into_iter().enumerate() {
            if n > 0 {
                ui.separator();
            }
            for a in TABLE.iter().filter(|a| in_group(group, a.name)) {
                // The Podcast face has no spectral display to show or to drag on.
                let dead = self.face == Face::Podcast && matches!(a.id, ActionId::ViewSpectralToggle | ActionId::ToolMarquee | ActionId::ToolLasso);
                let enabled = !dead && self.editor.as_ref().is_some_and(|e| e.enabled(a.id, &sel));
                let label = tr(&format!("action.{}", a.name));
                let keys = self.keymap.menu_text(Command::Action(a.id), mac);
                let atoms = (label.clone(), egui::Atom::grow(), egui::RichText::new(keys.clone()).weak());
                let layout = self.settings.channel_layout;
                let clicked = match a.id {
                    ActionId::SnapFrames | ActionId::ViewSpectralToggle => {
                        let mut on = if a.id == ActionId::SnapFrames { self.snap_frames } else { self.panels.is_shown("spectral") };
                        ui.add_enabled(enabled, Edged(egui::Checkbox::new(&mut on, atoms))).clicked()
                    }
                    ActionId::ChannelsLayered => {
                        ui.add_enabled(enabled, Edged(egui::RadioButton::new(layout == ChannelLayout::Layered, atoms))).clicked()
                    }
                    ActionId::ChannelsStacked => {
                        ui.add_enabled(enabled, Edged(egui::RadioButton::new(layout == ChannelLayout::Stacked, atoms))).clicked()
                    }
                    _ => ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(keys)).clicked(),
                };
                if clicked {
                    chosen = Some(a.id);
                }
            }
        }
        chosen
    }
}
