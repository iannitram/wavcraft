//! Per-frame internal file drag ghost, OS file drop handling, and window title sync.

use crate::app::*;

impl WaveApp {
    /// Handles internal file drag ghost, OS drops, hover hints, and title updates.
    pub(in crate::app) fn frame_ui_drag_drop(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        let mut dropped_single = None;
        let (dropped, dropped_all, hovering, dropped_without_path, pointer_pos, pointer_released) = ctx.input(|i| {
            (
                dropped_path(&i.raw.dropped_files),
                dropped_paths(&i.raw.dropped_files),
                !i.raw.hovered_files.is_empty(),
                !i.raw.dropped_files.is_empty() && dropped_path(&i.raw.dropped_files).is_none(),
                i.pointer.hover_pos().or_else(|| i.pointer.latest_pos()),
                i.pointer.any_released(),
            )
        });
        let dragging_internal = self.drag_file.is_some();
        self.mtv.drop_hover_pos = if self.mtv.show && (hovering || dragging_internal) { pointer_pos } else { None };
        if let Some(drag) = &self.drag_file
            && let Some(pos) = pointer_pos
        {
            let m = theme::metrics();
            egui::Area::new(egui::Id::new("file-drag-ghost"))
                .interactable(false)
                .order(egui::Order::Tooltip)
                .fixed_pos(pos + vec2(m.space_l, m.space_l))
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| ui.label(format!("+ {}", drag.name)));
                });
        }
        if dragging_internal && pointer_released {
            if let Some(drag) = self.drag_file.take()
                && self.mtv.show
                && v1::offered(Feature::Multitrack)
                && let Some(target) = pointer_pos.and_then(|p| self.mtv.drop_target_at(p))
            {
                let res = if let Some(path) = drag.path {
                    self.mtv.insert_files_on_tracks_at(&[path], Some(target))
                } else if let Some(idx) = drag.doc_idx {
                    let doc = match self.docs.locate(idx) {
                        Where::Current => self.doc.clone(),
                        Where::Parked(p) => self.docs.parked().get(p).and_then(|s| s.doc.clone()),
                    };
                    match doc.as_ref() {
                        Some(d) => self.mtv.insert_document_at(d, Some(target)),
                        None => Err("no open audio document".to_string()),
                    }
                } else {
                    Ok(())
                };
                if let Err(e) = res {
                    self.error = Some(e);
                }
            }
            self.mtv.drop_hover_pos = None;
        }
        let dropped_on_files = self.face == settings::Face::Studio
            && self.settings.layout_style == settings::LayoutStyle::Workbench
            && self.workbench_left_top == WorkbenchLeftTop::Files
            && pointer_pos.is_some_and(|p| self.workbench_files_rect.is_some_and(|r| r.contains(p)));
        if let Some(sess_path) = dropped_all.iter().find(|p| wavcraft_core::sesx::is_session_path(p)).cloned()
            && v1::offered(Feature::Multitrack)
        {
            self.open_multitrack_session(&sess_path);
        } else if !dropped_all.is_empty() && dropped_on_files {
            for p in dropped_all {
                if let Err(e) = self.import_file(p) {
                    self.error = Some(e);
                }
            }
        } else if self.mtv.show && v1::offered(Feature::Multitrack) && !dropped_all.is_empty() {
            let target = pointer_pos.and_then(|p| self.mtv.drop_target_at(p));
            if let Err(e) = self.mtv.insert_files_on_tracks_at(&dropped_all, target) {
                self.error = Some(e);
            }
        } else if let Some(path) = dropped {
            dropped_single = Some(path);
        } else if dropped_without_path {
            self.error = Some("The dropped item has no file path here, so it was not opened (use File › Open)".to_string());
        }
        if hovering {
            // The OS is carrying a file over the window: say what dropping does here.
            let drop_msg = if dropped_on_files {
                "Drop audio files to import into Files"
            } else if self.mtv.show && v1::offered(Feature::Multitrack) {
                "Drop audio files onto a track to insert into Multitrack"
            } else {
                "Drop a file to open it"
            };
            egui::Area::new(egui::Id::new("drop-hint")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
                ctx,
                |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| ui.heading(drop_msg));
                },
            );
        }
        self.send_title(ctx);
        dropped_single
    }
}
