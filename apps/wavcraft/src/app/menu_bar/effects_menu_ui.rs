//! Effects menu row list, top-level items, Generate submenu, and action dispatch.

use crate::app::*;

impl WaveApp {
    /// The rows the Effects menu draws for a build. `effects_menu` is the only caller in the app,
    /// and the v1 test calls this same fn, so the test guards the menu's row source.
    pub(crate) fn effects_menu_rows(release: bool) -> Vec<&'static actions::Action> {
        v1::effect_rows_in(release)
    }

    /// The Effects menu, laid out as Audition's: Show Effects Rack; Invert, Reverse, Silence and the
    /// Generate submenu; Match Loudness; then one submenu per category (`menus::EFFECT_GROUPS`),
    /// with the noise prints under Noise Reduction / Restoration and the DeClipper and DeClicker
    /// under Diagnostics. Effects run on the selection (the whole file with none) and the enabled
    /// channels; an effect with settings opens its dialog.
    pub(in crate::app) fn effects_menu(&mut self, ui: &mut egui::Ui) {
        let sel = self.selection_range();
        let mut chosen: Option<(ActionId, bool)> = None;
        let mut rack_shown = self.panels.is_shown("rack");
        if ui.menu_checkbox(&mut rack_shown, menus::bar::EFFECTS_RACK.label()).clicked() {
            self.set_panel("rack", rack_shown);
            if rack_shown {
                self.layout.activate("rack");
            }
            self.layout_dirty = true;
            ui.close();
        }
        ui.separator();
        let idle = self.saving.is_none() && self.running.is_none();
        let editor = self.editor.as_ref();
        let can = |id: ActionId| idle && editor.is_some_and(|e| e.enabled(id, &sel));
        let rows = Self::effects_menu_rows(v1::RELEASE);
        let (keymap, mac) = (&self.keymap, cfg!(target_os = "macos"));
        let row = |ui: &mut egui::Ui, a: &actions::Action, chosen: &mut Option<(ActionId, bool)>| {
            // An effect with settings opens its dialog (a "…" entry); one without runs at once.
            let has_dialog =
                matches!(a.id, ActionId::Effect(i) if wavcraft_core::effects::all().get(usize::from(i)).is_some_and(|e| !e.parameters().is_empty()));
            let text = if has_dialog { format!("{}…", a.menu) } else { a.menu.to_string() };
            let command = if a.name == "effect.noise_reduction" { Command::NoiseReductionDialog } else { Command::Action(a.id) };
            if ui.add_enabled(can(a.id), egui::Button::new(text).shortcut_text(keymap.menu_text(command, mac))).clicked() {
                *chosen = Some((a.id, has_dialog));
            }
        };
        for name in menus::EFFECTS_TOP {
            if let Some(a) = rows.iter().find(|a| a.name == *name) {
                row(ui, a, &mut chosen);
            }
        }
        if ui.add_enabled(can(ActionId::Silence), egui::Button::new("Silence")).clicked() {
            chosen = Some((ActionId::Silence, false));
        }
        let mut generator = None;
        ui.menu_button(menus::bar::GENERATE.label(), |ui| {
            for (i, g) in wavcraft_core::generate::all().iter().enumerate() {
                if ui.add_enabled(idle && editor.is_some(), egui::Button::new(format!("{}…", g.name().trim_start_matches("Generate ")))).clicked() {
                    generator = Some(i as u16);
                    ui.close();
                }
            }
        });
        ui.separator();
        let match_keys = keymap.menu_text(Command::Action(ActionId::ToggleMatchPanel), mac);
        if ui.add(egui::Button::new("Match Loudness").shortcut_text(match_keys)).clicked() {
            chosen = Some((ActionId::ToggleMatchPanel, false));
        }
        ui.separator();
        let (generator_res, diag_panel, noise_print) = (generator, false, None);
        let _ = generator_res;
        let (diag_panel, noise_print) = self.effects_menu_groups(ui, &sel, &rows, idle, &mut chosen, diag_panel, noise_print);
        self.effects_menu_finish(ui, generator, diag_panel, noise_print, chosen);
    }

    /// Executes the selected generator, diagnostics panel, noise print, or effect action.
    pub(in crate::app) fn effects_menu_finish(
        &mut self,
        ui: &mut egui::Ui,
        generator: Option<u16>,
        diag_panel: bool,
        noise_print: Option<bool>,
        chosen: Option<(ActionId, bool)>,
    ) {
        if let Some(i) = generator {
            self.stop_effect_preview();
            self.effect_dialog = EffectDialog::new_generator(i, None);
        }
        if diag_panel {
            self.diag.open = true;
            ui.close();
        }
        match noise_print {
            Some(true) => {
                ui.close();
                if let Some(path) = rfd::FileDialog::new().add_filter("Noise print", &["wcnp"]).set_file_name("noise.wcnp").save_file()
                    && let Err(e) = self.save_noise_print(&path)
                {
                    self.error = Some(e);
                }
            }
            Some(false) => {
                ui.close();
                if let Some(path) = rfd::FileDialog::new().add_filter("Noise print", &["wcnp"]).pick_file()
                    && let Err(e) = self.load_noise_print(&path)
                {
                    self.error = Some(e);
                }
            }
            None => {}
        }
        match chosen {
            Some((ActionId::Effect(i), true)) => {
                self.open_effect_dialog(i);
                ui.close();
            }
            Some((id, _)) => {
                let _ = self.run_action(id, ui.ctx());
            }
            None => {}
        }
    }
}
