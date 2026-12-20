//! Toolbar controls for FFT parameters, scan lifecycle, curve holds, and clipboard export.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wavcraft_core::DocState;
use wavcraft_core::analysis::freq::{FftWindow, MAX_FFT, MIN_FFT};
use wavcraft_core::doc::edit::ChannelMask;

use crate::freq_panel::MAX_HOLDS;
use crate::freq_panel::plot::Style;

use super::FreqPanel;

impl FreqPanel {
    /// Draw FFT size, window, plot style, log-axis toggle, and Scan/Cancel/Follow Cursor controls.
    pub(super) fn draw_toolbar(&mut self, ui: &mut egui::Ui, doc: &Arc<DocState>, channels: ChannelMask, selection: &std::ops::Range<u64>) {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("freq-fft").selected_text(format!("FFT {}", self.fft_size)).show_ui(ui, |ui| {
                let mut n = MIN_FFT;
                while n <= MAX_FFT {
                    ui.selectable_value(&mut self.fft_size, n, n.to_string());
                    n *= 2;
                }
            });
            egui::ComboBox::from_id_salt("freq-window").selected_text(self.window.name()).show_ui(ui, |ui| {
                for w in FftWindow::ALL {
                    ui.selectable_value(&mut self.window, w, w.name());
                }
            });
            egui::ComboBox::from_id_salt("freq-style").selected_text(self.style.name()).show_ui(ui, |ui| {
                for s in [Style::Lines, Style::Area, Style::Bars] {
                    ui.selectable_value(&mut self.style, s, s.name());
                }
            });
            ui.checkbox(&mut self.log_axis, "Log frequency");
            ui.separator();
            let has_selection = selection.end > selection.start;
            if self.scanning.is_some() {
                if ui.button("Cancel scan").clicked()
                    && let Some(s) = &self.scanning
                {
                    s.cancel.store(true, Ordering::Relaxed);
                }
            } else if ui
                .add_enabled(has_selection, egui::Button::new("Scan Selection"))
                .on_hover_text("Average the spectrum over the selected range")
                .clicked()
            {
                self.start_scan(doc, channels, selection.clone());
            }
            if self.scanned.is_some() && ui.button("Follow Cursor").on_hover_text("Drop the scan and show the spectrum under the cursor").clicked() {
                self.scanned = None;
            }
        });
    }

    /// Draw Hold, Clear Holds, and Copy Graph Data controls for the active spectrum.
    pub(super) fn draw_hold_controls(&mut self, ui: &mut egui::Ui, doc: &Arc<DocState>, channels: ChannelMask, cursor: u64) {
        ui.horizontal_wrapped(|ui| {
            let can_hold = self.scanning.is_none();
            if ui
                .add_enabled(can_hold, egui::Button::new(format!("Hold ({}/{MAX_HOLDS})", self.holds.len())))
                .on_hover_text("Keep this curve as a faint overlay")
                .clicked()
                && let Some(sp) = self.shown(doc, channels, cursor).cloned()
            {
                if self.holds.len() == MAX_HOLDS {
                    self.holds.remove(0);
                }
                self.holds.push(sp);
            }
            if ui.add_enabled(!self.holds.is_empty(), egui::Button::new("Clear Holds")).clicked() {
                self.holds.clear();
            }
            if ui
                .add_enabled(self.scanning.is_none(), egui::Button::new("Copy Graph Data"))
                .on_hover_text("Copy Hz and dB, tab separated, per channel")
                .clicked()
                && let Some(sp) = self.shown(doc, channels, cursor)
            {
                let text = sp.graph_data();
                ui.ctx().copy_text(text);
            }
        });
    }
}
