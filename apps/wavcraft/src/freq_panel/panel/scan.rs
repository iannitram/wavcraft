//! Live cursor spectrum caching and background selection-scan worker lifecycle.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wavcraft_core::DocState;
use wavcraft_core::analysis::freq::{self, FftWindow, Spectrum};
use wavcraft_core::doc::edit::ChannelMask;

use super::FreqPanel;

/// A scan on its worker thread.
pub(super) struct Scanning {
    pub(super) result: Receiver<Result<Option<Spectrum>, String>>,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) progress: Arc<AtomicU32>,
    /// The document step it reads (a scan of an older step is dropped when it finishes).
    pub(super) doc: usize,
}

/// What the cached cursor spectrum was made from.
#[derive(PartialEq)]
pub(super) struct LiveKey {
    doc: usize,
    frame: u64,
    fft: usize,
    window: FftWindow,
    channels: ChannelMask,
}

impl FreqPanel {
    /// The spectrum to show: the scan if there is one, else the one under the cursor.
    pub(super) fn shown(&mut self, doc: &Arc<DocState>, channels: ChannelMask, cursor: u64) -> Option<&Spectrum> {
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
    pub(crate) fn start_scan(&mut self, doc: &Arc<DocState>, channels: ChannelMask, range: std::ops::Range<u64>) {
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

    /// The running scan's stop flag, which also tells one scan from another.
    pub(crate) fn scan_flag(&self) -> Option<Arc<AtomicBool>> {
        self.scanning.as_ref().map(|s| s.cancel.clone())
    }

    /// Stop the running scan and drop its result.
    pub(crate) fn cancel_scan(&mut self) {
        if let Some(s) = self.scanning.take() {
            s.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Polls the active scan worker without blocking, adopting the result only if the document pointer still matches.
    pub(crate) fn poll(&mut self, doc: &Arc<DocState>) {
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
