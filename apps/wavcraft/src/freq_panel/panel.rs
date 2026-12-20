use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wavcraft_core::DocState;
use wavcraft_core::analysis::freq::{self, FftWindow, MAX_FFT, MIN_FFT, Spectrum};
use wavcraft_core::doc::edit::ChannelMask;

use crate::theme;

use super::plot::{self, PlotView, Style};
use super::{DEFAULT_FFT, MAX_HOLDS};

/// A scan on its worker thread.
struct Scanning {
    result: Receiver<Result<Option<Spectrum>, String>>,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU32>,
    /// The document step it reads (a scan of an older step is dropped when it finishes).
    doc: usize,
}

/// What the cached cursor spectrum was made from.
#[derive(PartialEq)]
struct LiveKey {
    doc: usize,
    frame: u64,
    fft: usize,
    window: FftWindow,
    channels: ChannelMask,
}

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

    /// The spectrum to show: the scan if there is one, else the one under the cursor.
    fn shown(&mut self, doc: &Arc<DocState>, channels: ChannelMask, cursor: u64) -> Option<&Spectrum> {
        if self.scanned.is_some() {
            return self.scanned.as_ref();
        }
        // Pointer identity tracks the immutable DocState snapshot so any edit invalidates the cached cursor FFT.
        let key = LiveKey {
            doc: Arc::as_ptr(doc) as usize,
            frame: cursor,
            fft: self.fft_size,
            window: self.window,
            channels: channels.within(doc.channel_count()),
        };
        if self.live.as_ref().is_none_or(|(k, _)| *k != key) {
            self.live = match freq::spectrum_at(doc, cursor, channels, self.fft_size, self.window) {
                Ok(sp) => Some((key, sp)),
                Err(e) => {
                    log::debug!(target: "wavcraft", "frequency analysis: {e}");
                    None
                }
            };
        }
        self.live.as_ref().map(|(_, s)| s)
    }

    /// Spawns a background worker thread to average the spectrum over `range`, replacing any prior scan state.
    fn start_scan(&mut self, doc: &Arc<DocState>, channels: ChannelMask, range: std::ops::Range<u64>) {
        self.error = None;
        let (tx, rx) = channel();
        let (cancel, progress) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let (d, c, p) = (doc.clone(), cancel.clone(), progress.clone());
        let (fft, window) = (self.fft_size, self.window);
        let spawned = std::thread::Builder::new().name("freq scan".into()).spawn(move || {
            let r = freq::scan_with_progress(&d, range, channels, fft, window, &c, Some(&p)).map_err(|e| e.to_string());
            let _ = tx.send(r);
        });
        match spawned {
            Ok(_) => self.scanning = Some(Scanning { result: rx, cancel, progress, doc: Arc::as_ptr(doc) as usize }),
            Err(e) => self.error = Some(format!("could not start the scan: {e}")),
        }
    }

    /// Polls the active scan worker without blocking, adopting the result only if the document pointer still matches.
    fn poll(&mut self, doc: &Arc<DocState>) {
        let Some(s) = &self.scanning else { return };
        match s.result.try_recv() {
            Ok(r) => {
                let same_doc = s.doc == Arc::as_ptr(doc) as usize;
                self.scanning = None;
                match r {
                    Ok(Some(sp)) if same_doc => self.scanned = Some(sp),
                    Ok(_) => {}
                    Err(e) => self.error = Some(e),
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.scanning = None;
                self.error = Some("the scan stopped unexpectedly".to_string());
            }
        }
    }
}
