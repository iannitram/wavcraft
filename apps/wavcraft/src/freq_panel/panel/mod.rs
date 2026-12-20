//! Frequency Analysis panel state, top-level draw entry point, and reset handling.

mod controls;
mod scan;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wavcraft_core::DocState;
use wavcraft_core::analysis::freq::{FftWindow, Spectrum};
use wavcraft_core::doc::edit::ChannelMask;

use crate::freq_panel::DEFAULT_FFT;
use crate::freq_panel::plot::{self, PlotView, Style};
use crate::theme;

use scan::{LiveKey, Scanning};

/// State and rendering controller for the Frequency Analysis panel.
pub struct FreqPanel {
    fft_size: usize,
    window: FftWindow,
    log_axis: bool,
    style: Style,
    scanning: Option<Scanning>,
    /// The result of the last scan, shown until cleared.
    scanned: Option<Spectrum>,
    live: Option<(LiveKey, Spectrum)>,
    holds: Vec<Spectrum>,
    error: Option<String>,
}

impl Default for FreqPanel {
    /// Initializes the Frequency Analysis panel with a 4096-point Hann FFT, log frequency axis, and line style.
    fn default() -> Self {
        FreqPanel {
            fft_size: DEFAULT_FFT,
            window: FftWindow::Hann,
            log_axis: true,
            style: Style::Lines,
            scanning: None,
            scanned: None,
            live: None,
            holds: Vec::new(),
            error: None,
        }
    }
}

impl FreqPanel {
    /// A new file was opened: nothing measured on the old one applies.
    pub fn reset(&mut self) {
        if let Some(s) = self.scanning.take() {
            s.cancel.store(true, Ordering::Relaxed);
        }
        self.scanned = None;
        self.live = None;
        self.holds.clear();
        self.error = None;
    }

    /// Draw the panel. `selection` is the selected frame range (empty is just the cursor).
    pub fn show(&mut self, ui: &mut egui::Ui, doc: Option<&Arc<DocState>>, channels: ChannelMask, selection: std::ops::Range<u64>) {
        ui.horizontal(|ui| {
            ui.heading("Frequency Analysis");
        });
        let Some(doc) = doc else {
            ui.label("No file open.");
            return;
        };
        self.poll(doc);
        let cursor = selection.start;

        self.draw_toolbar(ui, doc, channels, &selection);
        self.draw_hold_controls(ui, doc, channels, cursor);

        if let Some(s) = &self.scanning {
            ui.add(egui::ProgressBar::new(s.progress.load(Ordering::Relaxed) as f32 / 1000.0).text("Scanning…"));
            ui.ctx().request_repaint();
        }
        if let Some(e) = &self.error {
            ui.colored_label(theme::pal().alert, e);
        }

        let shown = self.shown(doc, channels, cursor).cloned();
        plot::draw_plot(
            ui,
            shown.as_ref(),
            &self.holds,
            PlotView { log: self.log_axis, style: self.style, window: self.window, is_scan: self.scanned.is_some() },
        );
    }
}
