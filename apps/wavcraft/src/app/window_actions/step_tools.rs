//! Podcast step bar, step tool execution, and Window › Tools panel.

use crate::app::*;

impl WaveApp {
    /// The Podcast face's step bar (M1.5) and active step's tools (M1.7-M1.11): Record, Clean,
    /// Check, Publish on one row, followed by the current step's tool buttons (and input meter
    /// during Record).
    pub(in crate::app) fn step_bar(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        let min = faces::button_min_size();
        let mut clicked_tool: Option<&'static str> = None;
        ui.horizontal(|ui| {
            for (n, step) in faces::Step::ALL.into_iter().enumerate() {
                // Numbered and joined with arrows: the steps go in this order.
                if n > 0 {
                    ui.weak("→");
                }
                ui.weak(format!("{}.", n + 1));
                if ui.add(egui::Button::new(step.label()).selected(self.step == step).min_size(min)).clicked() {
                    chosen = Some(step);
                }
            }
        });
        // The line sets the step's own tools apart from the steps.
        ui.separator();
        ui.horizontal(|ui| {
            for &tool in faces::tools(self.step) {
                let label = faces::tool_label(tool);
                if label.is_empty() {
                    continue;
                }
                let blocked = self.step_tool_blocked(tool);
                let button = ui.add_enabled(blocked.is_none(), egui::Button::new(label).min_size(min));
                if button.on_disabled_hover_text(blocked.unwrap_or_default()).clicked() {
                    clicked_tool = Some(tool);
                }
            }
        });
        if self.step == faces::Step::Record {
            self.input_strip(ui);
            self.meters.panel(ui);
        }
        if let Some(step) = chosen {
            self.step = step;
        }
        if let Some(tool) = clicked_tool {
            let ctx = ui.ctx().clone();
            let result = self.run_step_tool(tool, &ctx);
            self.report(result);
        }
    }

    /// Run one Podcast step tool by its `faces::tools` name (M1.7-M1.11).
    pub(in crate::app) fn run_step_tool(&mut self, name: &str, ctx: &egui::Context) -> Result<(), String> {
        match name {
            "record.start" => self.quick_record().map(|_| ()),
            "record.stop" => match self.finish_recording(true, ctx) {
                Some(t) if t.error.is_none() => Ok(()),
                Some(t) => Err(format!("the take stopped early: {} (kept at {})", t.error.unwrap_or_default(), t.path.display())),
                None => Err("not recording".to_string()),
            },
            "match.run" => {
                if let Some(why) = self.edit_lock() {
                    return Err(why.to_string());
                }
                if self.running.is_some() || self.saving.is_some() || self.matcher.animating() {
                    return Err("wait for the current job to finish".to_string());
                }
                let Some(e) = &self.editor else {
                    return Err("Match Loudness needs an open file".to_string());
                };
                // On the Match Loudness panel's worker, never the UI thread; finish_match applies it.
                self.matcher.target = Target::PODCAST;
                self.matcher.start_run(e.history.current().clone());
                Ok(())
            }
            "file.saveAsMp3" => {
                if self.editor.is_none() {
                    return Err("Save As MP3 needs an open file".to_string());
                }
                self.open_export_dialog();
                self.export_choice = ExportChoice { format: SaveFormat::Mp3, ..self.export_choice }.fitted();
                Ok(())
            }
            "effect.noise_reduction" => self.run_command(Command::NoiseReductionDialog, ctx).map(|_| ()),
            _ => match actions::id_by_name(name) {
                Some(id) => self.run_action(id, ctx).map(|_| ()),
                None => Err(format!("no action named {name:?}")),
            },
        }
    }

    /// Window › Tools: the tools by name, the active one selected; unbuilt ones greyed.
    pub(in crate::app) fn tools_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Tools");
        for t in menus::TOOLS.iter().filter(|t| v1::tool_offered_in(v1::RELEASE, t.name)) {
            let on = t.tool.is_some_and(|x| x == self.tool);
            if ui
                .add_enabled(t.tool.is_some(), egui::Button::new(t.label).selected(on).min_size(vec2(ui.available_width(), 0.0)))
                .on_hover_text(t.hint)
                .clicked()
                && let Some(tool) = t.tool
            {
                self.tool = tool;
            }
        }
    }
}
