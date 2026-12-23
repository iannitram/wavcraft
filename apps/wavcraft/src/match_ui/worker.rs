use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wavcraft_core::DocState;
use wavcraft_core::loudness::{self, Loudness};
use wavcraft_core::match_loudness::{self, MatchResult};

use super::model::{EMPTY, Finished, MatchUi};

pub(super) enum Work {
    Scan(Receiver<io::Result<Loudness>>),
    Run(Receiver<Result<MatchResult, String>>, Arc<DocState>),
}

pub(super) struct Job {
    pub(super) work: Work,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) progress: Arc<AtomicU32>,
    pub(super) what: &'static str,
}

impl MatchUi {
    /// Scan `state` on a worker.
    pub fn start_scan(&mut self, state: Arc<DocState>, name: String) {
        let (tx, rx) = channel();
        let (cancel, progress) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let (c, p) = (cancel.clone(), progress.clone());
        let n = name.clone();
        self.status = None;
        self.result = None;
        if std::thread::Builder::new()
            .name("match-scan".into())
            .spawn(move || {
                let len = state.len_frames();
                let _ = tx.send(loudness::measure(&state, 0..len, &c, &mut |f| p.store((f * 1000.0) as u32, Ordering::Relaxed)));
            })
            .is_ok()
        {
            self.job = Some(Job { work: Work::Scan(rx), cancel, progress, what: "Scanning" });
            self.scan = Some((n, Loudness { frames: 0, ..EMPTY }));
        }
    }

    /// Run the match on `state` on a worker.
    pub fn start_run(&mut self, state: Arc<DocState>) {
        let (tx, rx) = channel();
        let (cancel, progress) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let (c, p, target, base) = (cancel.clone(), progress.clone(), self.target, state.clone());
        // Reuse the cached scan only when its frame count still matches `state` so stale measurements are not applied.
        let before = self.scan.as_ref().map(|(_, m)| *m).filter(|m| m.frames == state.len_frames());
        self.status = None;
        self.result = None;
        if std::thread::Builder::new()
            .name("match-run".into())
            .spawn(move || {
                let r = match_loudness::run(&state, &target, before, &c, &mut |f| p.store((f * 1000.0) as u32, Ordering::Relaxed));
                let _ = tx.send(r.map_err(|e| e.to_string()));
            })
            .is_ok()
        {
            self.job = Some(Job { work: Work::Run(rx, base), cancel, progress, what: "Matching" });
        }
    }

    /// Non-blocking poll of the active `Scan` or `Run` worker channel, transitioning `self.job` to `scan`, `finished`, or `status`.
    pub(super) fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        match &job.work {
            Work::Scan(rx) => {
                let outcome = match rx.try_recv() {
                    Ok(r) => r,
                    Err(TryRecvError::Empty) => return,
                    Err(TryRecvError::Disconnected) => Err(io::Error::other("the scan stopped unexpectedly")),
                };
                self.job = None;
                match outcome {
                    Ok(m) => {
                        if let Some((_, slot)) = &mut self.scan {
                            *slot = m;
                        }
                    }
                    Err(e) => {
                        self.scan = None;
                        self.status =
                            Some((false, if e.kind() == io::ErrorKind::Interrupted { "Scan cancelled".to_string() } else { e.to_string() }));
                    }
                }
            }
            Work::Run(rx, base) => {
                let outcome = match rx.try_recv() {
                    Ok(r) => r,
                    Err(TryRecvError::Empty) => return,
                    Err(TryRecvError::Disconnected) => Err("the match stopped unexpectedly".to_string()),
                };
                let base = base.clone();
                let cancel = job.cancel.clone();
                self.job = None;
                match outcome {
                    Ok(result) => self.finished = Some(Finished { base, result, cancel }),
                    Err(e) => self.status = Some((false, e)),
                }
            }
        }
    }
}
