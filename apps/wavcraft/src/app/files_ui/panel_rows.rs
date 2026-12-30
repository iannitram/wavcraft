//! Files panel row events, filter header, column header, channel sub-rows, and cells.

use crate::app::*;

/// Actions queued by clicking or right-clicking rows inside the Files panel.
#[derive(Default)]
pub(in crate::app) struct FilesPanelEvents {
    pub(in crate::app) toggle: Option<files::Row>,
    pub(in crate::app) pick_channel: Option<(usize, usize)>,
    pub(in crate::app) go: Option<usize>,
    pub(in crate::app) open: bool,
    pub(in crate::app) close: bool,
    pub(in crate::app) reveal: bool,
    pub(in crate::app) import: bool,
    pub(in crate::app) unlist: Option<usize>,
    pub(in crate::app) insert_mt: Option<PathBuf>,
}

impl WaveApp {
    /// Draw the Files panel filter box and collect the sorted/filtered lines to display.
    #[allow(clippy::type_complexity)]
    pub(in crate::app) fn files_panel_prepare(&mut self, ui: &mut egui::Ui) -> (Vec<(files::Row, Option<usize>)>, Vec<files::Col>, f32, bool, usize) {
        self.workbench_files_rect = Some(ui.max_rect());
        ui.heading("Files");
        ui.horizontal(|ui| {
            ui.label("Filter");
            ui.text_edit_singleline(&mut self.files.filter);
        });
        self.refresh_meta();
        let rows = self.file_rows();
        let shown: Vec<(files::Row, Option<usize>)> = self
            .files
            .lines(&rows)
            .into_iter()
            .map(|l| match l {
                files::Line::File(r) => (r.clone(), None),
                files::Line::Channel { row, ch } => (row.clone(), Some(ch)),
            })
            .collect();
        let cur = self.docs.current();
        let busy = self.saving.is_some() || self.making.is_some() || self.save_all.is_some();
        let columns = self.files.columns.clone();
        let buttons = 2.0 * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y);
        let table_height = (ui.available_height() - buttons - ui.spacing().item_spacing.y).max(3.0 * ui.spacing().interact_size.y);
        (shown, columns, table_height, busy, cur)
    }

    /// Draw the sortable column header row for the Files grid.
    pub(in crate::app) fn files_panel_header(&mut self, ui: &mut egui::Ui, columns: &[files::Col]) {
        ui.label("");
        for &col in columns {
            let arrow = match self.files.sort {
                Some((c, true)) if c == col => " ▲",
                Some((c, false)) if c == col => " ▼",
                _ => "",
            };
            if ui.button(format!("{}{arrow}", col.title())).clicked() {
                self.files.click_header(col);
            }
        }
        ui.end_row();
    }

    /// Draw an expanded channel sub-row inside the Files grid.
    pub(in crate::app) fn files_panel_channel_row(
        &self,
        ui: &mut egui::Ui,
        r: &files::Row,
        ch: usize,
        columns: &[files::Col],
        cur: usize,
        ev: &mut FilesPanelEvents,
    ) {
        ui.label("");
        for k in 0..columns.len() {
            let text = if k == 0 {
                format!("    {} {}", if r.channel_active(ch) && r.doc == cur { "●" } else { "○" }, files::channel_label(r.channels, ch))
            } else {
                String::new()
            };
            if ui.selectable_label(false, text).on_hover_text("Edit only this channel").clicked() {
                ev.pick_channel = Some((r.doc, ch));
            }
        }
        ui.end_row();
    }

    /// Draw one cell of a file row, handling drag-start and click selection.
    pub(in crate::app) fn files_panel_cell(
        &mut self,
        ui: &mut egui::Ui,
        r: &files::Row,
        col: files::Col,
        on: bool,
        ev: &mut FilesPanelEvents,
    ) -> egui::Response {
        let text = egui::RichText::new(r.cell(col));
        let cell = egui::Button::selectable(on, if r.imported { text.weak() } else { text }).sense(Sense::click_and_drag());
        let tip = "Click to open; drag onto Multitrack to place as clip";
        let resp = if col == files::Col::Name {
            let full = if r.path.is_empty() { &r.name } else { &r.path };
            ui.scope(|ui| {
                ui.set_max_width(theme::metrics().text_field_standard_width);
                ui.add(cell.truncate())
            })
            .inner
            .on_hover_text(format!("{full}\n{tip}"))
        } else {
            ui.add(cell).on_hover_text(tip)
        };
        if resp.drag_started() {
            self.drag_file = Some(FileDrag {
                name: r.name.clone(),
                path: (!r.path.is_empty()).then(|| PathBuf::from(&r.path)),
                doc_idx: (!r.imported).then_some(r.doc),
            });
        }
        if resp.clicked() || resp.double_clicked() {
            ev.go = Some(r.doc);
        }
        resp
    }
}
