//! Declip, declick, diagnostic scanning/repair, and diagnostics panel UI.

use crate::app::*;

impl WaveApp {
    /// Run DeClipper with `[threshold_db, min_run]` on the selection (the whole file when none).
    pub(in crate::app) fn run_declip(&mut self, params: Vec<f64>, ctx: &egui::Context) -> Result<bool, String> {
        if self.saving.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if self.running.is_some() {
            return Err("wait for the background job to finish, or cancel it".to_string());
        }
        let sel = self.selection_range();
        let Some(editor) = self.editor.as_mut() else { return Err("no file is open".to_string()) };
        match editor.run_declip(params, sel) {
            Ok(out) => {
                self.selection = Selection { anchor: out.selection.start as usize, head: out.selection.end as usize };
                self.error = None;
                self.notice = out.message;
                if out.doc_changed {
                    self.rebuild(ctx);
                }
                Ok(out.doc_changed)
            }
            Err(e) => {
                let why = format!("DeClipper: {e}");
                log::warn!(target: "wavcraft", "{why}");
                self.error = Some(why.clone());
                Err(why)
            }
        }
    }

    /// Run DeClicker (`[sensitivity, max_width_ms]`) or Automatic Click Remover
    /// (`[threshold, complexity]`) on the selection (the whole file when none).
    pub(in crate::app) fn run_declick(&mut self, params: Vec<f64>, auto: bool, ctx: &egui::Context) -> Result<bool, String> {
        if self.saving.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if self.running.is_some() {
            return Err("wait for the background job to finish, or cancel it".to_string());
        }
        let sel = self.selection_range();
        let name = if auto { "Automatic Click Remover" } else { "DeClicker" };
        let Some(editor) = self.editor.as_mut() else { return Err("no file is open".to_string()) };
        let result = if auto { editor.run_auto_click(params, sel) } else { editor.run_declick(params, sel) };
        match result {
            Ok(out) => {
                self.selection = Selection { anchor: out.selection.start as usize, head: out.selection.end as usize };
                self.error = None;
                self.notice = out.message;
                if out.doc_changed {
                    self.rebuild(ctx);
                }
                Ok(out.doc_changed)
            }
            Err(e) => {
                let why = format!("{name}: {e}");
                log::warn!(target: "wavcraft", "{why}");
                self.error = Some(why.clone());
                Err(why)
            }
        }
    }

    /// Scan for the Diagnostics window with `tool` on the selection (the whole file when none).
    pub(in crate::app) fn diag_scan(&mut self, tool: wavcraft_core::diagnostics::Tool, ctx: &egui::Context) -> Result<(), String> {
        let sel = self.selection_range();
        let Some(editor) = self.editor.as_ref() else { return Err("no file is open".to_string()) };
        let doc = editor.history.current().clone();
        let channels = editor.channels.within(doc.channel_count());
        self.diag.set_tool(tool);
        self.diag.start_scan(tool, doc, sel, channels, ctx);
        Ok(())
    }

    /// Repair `rows` of the Diagnostics list as one undo step; returns (repaired, skipped).
    pub(in crate::app) fn diag_repair(&mut self, rows: &[usize], ctx: &egui::Context) -> Result<(usize, usize), String> {
        if self.saving.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if self.running.is_some() {
            return Err("wait for the background job to finish, or cancel it".to_string());
        }
        let Some(editor) = self.editor.as_mut() else { return Err("no file is open".to_string()) };
        let (tool, doc, regions) = self.diag.plan(rows, editor.history.current())?;
        let cancel = AtomicBool::new(false);
        match tool.repair(&doc, &regions, editor.crossfades, &cancel) {
            Ok(r) => {
                let changed = !r.edit.is_noop();
                editor.history.push_edit(r.edit);
                self.error = None;
                self.notice = changed.then(|| tool.label().to_string());
                self.diag.say(format!("{}: {} repaired, {} skipped. The list is stale; scan again.", tool.label(), r.repaired, r.skipped));
                if changed {
                    self.rebuild(ctx);
                }
                Ok((r.repaired, r.skipped))
            }
            Err(e) => {
                let why = format!("{}: {e}", tool.label());
                log::warn!(target: "wavcraft", "{why}");
                self.error = Some(why.clone());
                Err(why)
            }
        }
    }

    /// Helper method `diagnostics_ui` on `WaveApp`.
    pub(in crate::app) fn diagnostics_ui(&mut self, ctx: &egui::Context) {
        self.diag.poll();
        let busy = self.saving.is_some() || self.rebuilding.is_some() || self.running.is_some();
        let current = self.editor.as_ref().map(|e| e.history.current().clone());
        match self.diag.ui(ctx, current.as_ref(), busy) {
            Some(Ask::Scan) => {
                let tool = self.diag.tool();
                let _ = self.diag_scan(tool, ctx);
            }
            Some(Ask::Cancel) => self.diag.cancel(),
            Some(Ask::Goto(r)) => {
                self.selection = Selection { anchor: r.start as usize, head: r.end() as usize };
                self.halt_play();
                let frames = self.doc.as_ref().map_or(0, Document::frames);
                self.view.reveal(r.start as f64, self.editor_width, frames);
            }
            Some(Ask::Repair(rows)) => {
                let _ = self.diag_repair(&rows, ctx);
            }
            None => {}
        }
    }
}
