use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{TryRecvError, channel};

use wavcraft_core::DocState;
use wavcraft_core::diagnostics::Tool;
use wavcraft_core::doc::edit::{ChannelMask, EditError};

use super::state::{DiagPanel, Running, Scanned};

impl DiagPanel {
    /// Scan `range` of `channels` of `doc` on a worker thread. Any scan under way is cancelled.
    pub fn start_scan(&mut self, tool: Tool, doc: Arc<DocState>, range: Range<u64>, channels: ChannelMask, ctx: &egui::Context) {
        self.cancel();
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (flag, ctx) = (cancel.clone(), ctx.clone());
        let spawned = std::thread::Builder::new().name("diagnostics scan".into()).spawn(move || {
            let run = || -> Result<Scanned, EditError> {
                let found = tool.scan(&doc, range, channels, &flag)?;
                let skipped = tool.skipped(&doc, &found.regions, &flag)?;
                Ok(Scanned { tool, doc: doc.clone(), regions: found.regions, skipped, truncated: found.truncated })
            };
            let _ = tx.send(run().map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
        if spawned.is_err() {
            self.message = "Could not start the scan".to_string();
            return;
        }
        self.found = None;
        self.selected.clear();
        self.message.clear();
        self.running = Some(Running { rx, cancel });
    }

    /// The running scan's stop flag, which also tells one scan from another.
    pub fn scan_flag(&self) -> Option<Arc<AtomicBool>> {
        self.running.as_ref().map(|r| r.cancel.clone())
    }

    /// Cancels any active diagnostics scan by setting its atomic cancel flag and detaching the worker handle.
    pub fn cancel(&mut self) {
        if let Some(r) = self.running.take() {
            r.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Drop any running scan and any finished scan (when a document closes).
    pub fn forget(&mut self) {
        self.cancel();
        self.found = None;
        self.selected.clear();
        self.message.clear();
    }

    /// Take a finished scan in; a control-channel scan waiting for it gets its answer.
    pub fn poll(&mut self) {
        let Some(r) = self.running.as_ref() else { return };
        let result = match r.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the scan stopped unexpectedly".to_string()),
        };
        self.running = None;
        let answer = match result {
            Ok(s) => {
                let skipped = s.skipped.iter().filter(|&&x| x).count();
                let a = format!("OK regions={} skipped={skipped}", s.regions.len());
                self.message.clear();
                self.found = Some(s);
                a
            }
            Err(why) => {
                self.message = format!("Scan: {why}");
                format!("ERR {}", self.message)
            }
        };
        if let Some(tx) = self.reply.take() {
            let _ = tx.send(answer);
        }
    }
}
