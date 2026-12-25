//! Amplitude/Loudness statistics window and background measurement worker.

use super::MetersUi;
use crate::dialog::Dialog;
use crate::theme;

use std::io;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wavcraft_core::DocState;
use wavcraft_core::loudness::{self, Loudness};

/// A measurement running on a worker thread.
pub(super) struct Running {
    scope: String,
    result: Receiver<io::Result<Loudness>>,
    pub(super) cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU32>,
}

impl MetersUi {
    /// The statistics window. `measure` is the state and range a click on Measure would use.
    pub fn stats_window(&mut self, ctx: &egui::Context, target: Option<(Arc<DocState>, Range<u64>, String)>) {
        self.poll();
        let mut open = self.show_stats;
        Dialog::new("Amplitude/Loudness Statistics").window(ctx).open(&mut open).show(ctx, |ui| {
            let can = target.is_some() && self.running.is_none();
            if ui.add_enabled(can, egui::Button::new("Measure")).clicked()
                && let Some((state, range, scope)) = target.clone()
            {
                self.start(state, range, scope);
            }
            if let Some(r) = &self.running {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Measuring {}… {}%", r.scope, r.progress.load(Ordering::Relaxed) / 10));
                    if ui.button("Cancel").clicked() {
                        r.cancel.store(true, Ordering::Relaxed);
                    }
                });
            } else if let Some((scope, result)) = &self.done {
                ui.label(format!("Measured: {scope}"));
                match result {
                    Ok(m) => stats_grid(ui, m),
                    Err(e) => {
                        ui.colored_label(theme::pal().alert, e);
                    }
                }
            } else {
                ui.label("Measures the selection, or the whole file when nothing is selected.");
            }
        });
        self.show_stats = open;
    }

    /// Start measuring on a worker thread.
    pub fn start(&mut self, state: Arc<DocState>, range: Range<u64>, scope: String) {
        if let Some(r) = self.running.take() {
            r.cancel.store(true, Ordering::Relaxed);
        }
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU32::new(0));
        let (c, p) = (cancel.clone(), progress.clone());
        let started = std::thread::Builder::new().name("loudness".into()).spawn(move || {
            let r = loudness::measure(&state, range, &c, &mut |f| p.store((f * 1000.0) as u32, Ordering::Relaxed));
            let _ = tx.send(r);
        });
        if started.is_ok() {
            self.running = Some(Running { scope, result: rx, cancel, progress });
        } else {
            self.done = Some((scope, Err("could not start the measurement".to_string())));
        }
    }

    /// The running measurement's stop flag, which also tells one from another.
    pub fn scan_flag(&self) -> Option<Arc<AtomicBool>> {
        self.running.as_ref().map(|r| r.cancel.clone())
    }

    /// Stop the running measurement and drop its result.
    pub fn cancel_scan(&mut self) {
        if let Some(r) = self.running.take() {
            r.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Take a finished measurement's result.
    pub fn poll(&mut self) {
        let Some(r) = &self.running else { return };
        let outcome = match r.result.try_recv() {
            Ok(Ok(m)) => Ok(m),
            Ok(Err(e)) if e.kind() == io::ErrorKind::Interrupted => Err("cancelled".to_string()),
            Ok(Err(e)) => Err(e.to_string()),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the measurement stopped unexpectedly".to_string()),
        };
        if let Some(r) = self.running.take() {
            self.done = Some((r.scope, outcome));
        }
    }
}

fn db_text(v: f64, unit: &str) -> String {
    if v.is_finite() { format!("{v:.1} {unit}") } else { format!("-inf {unit}") }
}

fn stats_grid(ui: &mut egui::Ui, m: &Loudness) {
    egui::Grid::new("loudness-stats").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
        let mut row = |name: &str, value: String| {
            ui.label(name);
            ui.monospace(value);
            ui.end_row();
        };
        row("Integrated loudness", db_text(m.integrated_lufs, "LUFS"));
        row("Loudness range", format!("{:.1} LU", m.range_lu));
        row("Max momentary", db_text(m.max_momentary_lufs, "LUFS"));
        row("True peak", db_text(m.true_peak_dbtp, "dBTP"));
        row("Sample peak", db_text(m.sample_peak_dbfs, "dBFS"));
        row("Length", format!("{} frames", m.frames));
    });
}
