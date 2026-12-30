//! Effects menu category submenus, Diagnostics, Noise Reduction, and extra entries.

use crate::app::*;

impl WaveApp {
    /// Renders Effects menu category submenus, uncategorized effects, and extra entries.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn effects_menu_groups(
        &mut self,
        ui: &mut egui::Ui,
        sel: &Range<u64>,
        rows: &[&'static actions::Action],
        idle: bool,
        chosen: &mut Option<(ActionId, bool)>,
        mut diag_panel: bool,
        mut noise_print: Option<bool>,
    ) -> (bool, Option<bool>) {
        let editor = self.editor.as_ref();
        let can = |id: ActionId| idle && editor.is_some_and(|e| e.enabled(id, sel));
        let (keymap, mac) = (&self.keymap, cfg!(target_os = "macos"));
        let row = |ui: &mut egui::Ui, a: &actions::Action, chosen: &mut Option<(ActionId, bool)>| {
            let has_dialog =
                matches!(a.id, ActionId::Effect(i) if wavcraft_core::effects::all().get(usize::from(i)).is_some_and(|e| !e.parameters().is_empty()));
            let text = if has_dialog { format!("{}…", a.menu) } else { a.menu.to_string() };
            let command = if a.name == "effect.noise_reduction" { Command::NoiseReductionDialog } else { Command::Action(a.id) };
            if ui.add_enabled(can(a.id), egui::Button::new(text).shortcut_text(keymap.menu_text(command, mac))).clicked() {
                *chosen = Some((a.id, has_dialog));
            }
        };
        let diagnostics = menus::bar::DIAGNOSTICS.offered_in(v1::RELEASE);
        for (group, _) in menus::EFFECT_GROUPS {
            let members: Vec<&&actions::Action> = rows.iter().filter(|a| menus::effect_group(a.name) == Some(*group)).collect();
            let extra = matches!(*group, "Diagnostics" | "Noise Reduction / Restoration");
            if members.is_empty() && !extra {
                continue;
            }
            menu_scroll::submenu(ui, *group, |ui| match *group {
                "Noise Reduction / Restoration" => {
                    let keys = keymap.menu_text(Command::Action(ActionId::CaptureNoisePrint), mac);
                    if ui.add_enabled(can(ActionId::CaptureNoisePrint), egui::Button::new("Capture Noise Print").shortcut_text(keys)).clicked() {
                        *chosen = Some((ActionId::CaptureNoisePrint, false));
                    }
                    for a in members.iter().filter(|a| a.name == "effect.noise_reduction") {
                        row(ui, a, chosen);
                    }
                    if ui.add_enabled(wavcraft_core::noise::current().is_some(), egui::Button::new(menus::bar::SAVE_NOISE_PRINT.label())).clicked() {
                        noise_print = Some(true);
                    }
                    if ui.button(menus::bar::LOAD_NOISE_PRINT.label()).clicked() {
                        noise_print = Some(false);
                    }
                    ui.separator();
                    if diagnostics && ui.add_enabled(can(ActionId::AutoClick), egui::Button::new(menus::bar::CLICK_REMOVER.label())).clicked() {
                        *chosen = Some((ActionId::AutoClick, false));
                    }
                    for a in members.iter().filter(|a| a.name != "effect.noise_reduction") {
                        row(ui, a, chosen);
                    }
                }
                "Diagnostics" => {
                    if diagnostics {
                        for (id, text) in [(ActionId::DeClick, menus::bar::DECLICKER.label()), (ActionId::DeClip, menus::bar::DECLIPPER.label())] {
                            if ui.add_enabled(can(id), egui::Button::new(text)).clicked() {
                                *chosen = Some((id, false));
                            }
                        }
                    }
                    if ui.add_enabled(can(ActionId::DeleteSilence), egui::Button::new("Delete Silence")).clicked() {
                        *chosen = Some((ActionId::DeleteSilence, false));
                    }
                    for a in &members {
                        row(ui, a, chosen);
                    }
                    if diagnostics {
                        ui.separator();
                        if ui.button(menus::bar::DIAGNOSTICS.label()).clicked() {
                            diag_panel = true;
                        }
                    }
                }
                _ => {
                    for a in &members {
                        row(ui, a, chosen);
                    }
                }
            });
        }
        // Anything not yet given a category (a newly registered effect) still has a home.
        let others: Vec<&&actions::Action> =
            rows.iter().filter(|a| !menus::EFFECTS_TOP.contains(&a.name) && menus::effect_group(a.name).is_none()).collect();
        if !others.is_empty() {
            ui.menu_button("Other", |ui| {
                for a in &others {
                    row(ui, a, chosen);
                }
            });
        }
        ui.separator();
        for e in menus::effects_extra() {
            match e {
                Entry::Item(item) => {
                    if ui.add_enabled(self.item_enabled(&item), egui::Button::new(item.label)).clicked()
                        && let Cmd::Action(a) = item.cmd
                    {
                        *chosen = Some((a, false));
                    }
                }
                Entry::Sep => {
                    ui.separator();
                }
            }
        }
        (diag_panel, noise_print)
    }
}
