//! The work a quit would cut off: its names, which piece of work each one is, and stopping it.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use wavcraft_core::i18n::tr;

use super::super::WaveApp;

/// Which run of a piece of work this is: one started later never matches.
#[derive(Clone)]
pub(super) enum Token {
    Flag(Arc<AtomicBool>),
    Progress(Arc<AtomicU32>),
    At(Instant),
    File(PathBuf),
    Serial(u64),
}

impl PartialEq for Token {
    /// The same run of the same work.
    fn eq(&self, other: &Token) -> bool {
        match (self, other) {
            (Token::Flag(a), Token::Flag(b)) => Arc::ptr_eq(a, b),
            (Token::Progress(a), Token::Progress(b)) => Arc::ptr_eq(a, b),
            (Token::At(a), Token::At(b)) => a == b,
            (Token::File(a), Token::File(b)) => a == b,
            (Token::Serial(a), Token::Serial(b)) => a == b,
            _ => false,
        }
    }
}

/// The names of the work a quit would cut off.
#[derive(Default)]
pub(in crate::app) struct Work {
    /// Work whose result is lost if it is stopped.
    pub(in crate::app) droppable: Vec<String>,
    /// Which run each of `droppable` is.
    pub(super) tokens: Vec<Token>,
    /// Files being written: never stopped by quitting.
    pub(in crate::app) writing: Vec<String>,
}

impl Work {
    /// Name a piece of droppable work, if it is running (`token` says which run).
    fn add(&mut self, name: String, token: Option<Token>) {
        if let Some(token) = token {
            self.droppable.push(name);
            self.tokens.push(token);
        }
    }

    /// The names of the droppable work `consent` does not cover.
    pub(super) fn unnamed_in(&self, consent: &[Token]) -> Vec<&str> {
        self.droppable.iter().zip(&self.tokens).filter(|(_, t)| !consent.contains(t)).map(|(n, _)| n.as_str()).collect()
    }
}

impl WaveApp {
    /// What is running now. Only what the user started is named: scans and refreshes the app
    /// starts by itself (recovery, peaks, the spectral picture, the check summary) are not.
    pub(in crate::app) fn quit_work(&self) -> Work {
        let mut work = Work::default();
        let flag = |f: &Arc<AtomicBool>| Token::Flag(f.clone());
        work.add(tr("work.transcribe"), self.transcript_run.cancel_flag().map(Token::Flag));
        work.add(tr("work.episode_check"), self.check_run.cancel_flag().map(Token::Flag));
        work.add(tr("work.open_append"), self.appending.as_ref().map(|a| flag(&a.cancel)));
        work.add(tr("work.match_loudness"), self.matcher.run_flag().map(Token::Flag));
        work.add(tr("work.insert_audio"), self.inserting.as_ref().map(|i| flag(&i.cancel)));
        work.add(tr("work.mixdown"), self.opening.as_ref().filter(|o| o.fresh).map(|o| flag(&o.cancel)));
        work.add(tr("work.take"), self.integrating.as_ref().map(|i| Token::File(i.path.clone())));
        work.add(tr("work.timed_record"), self.rec.armed_at().map(Token::At));
        if let Some(r) = &self.running {
            work.add(r.job.label().to_string(), Some(Token::Flag(r.job.cancel_flag())));
        }
        if let Some(m) = &self.making {
            work.add(m.what.to_string(), Some(Token::Progress(m.progress.clone())));
        }
        work.add(tr("work.diagnostics"), self.diag.scan_flag().map(Token::Flag));
        work.add(tr("work.sample_stats"), self.stats.scan_flag().map(Token::Flag));
        work.add(tr("work.loudness_stats"), self.meters.scan_flag().map(Token::Flag));
        work.add(tr("work.freq_scan"), self.freq.scan_flag().map(Token::Flag));
        work.add(tr("work.match_scan"), self.matcher.scan_flag().map(Token::Flag));
        work.add(tr("work.vst3_scan"), self.rack.scan_serial().map(Token::Serial));
        work.add(tr("work.mic_check"), self.mic.as_ref().map(|m| Token::At(m.started)));
        for (on, key) in [(self.saving.is_some(), "work.save"), (self.save_all.is_some(), "work.save_all"), (self.batch.running(), "work.batch")] {
            if on {
                work.writing.push(tr(key));
            }
        }
        work.writing.extend(self.batch_write.as_ref().map(|b| b.what.to_string()));
        work
    }

    /// Whether any droppable work is running.
    pub(super) fn quit_has_work(&self) -> bool {
        !self.quit_work().droppable.is_empty()
    }

    /// Whether something runs that the user has not agreed to stop.
    pub(super) fn quit_unasked(&self) -> bool {
        let work = self.quit_work();
        !work.writing.is_empty() || !work.unnamed_in(&self.quit.consent).is_empty()
    }

    /// Stop everything droppable, as the owner chose.
    pub(in crate::app) fn drop_work(&mut self) {
        self.transcript_run.cancel();
        self.check_run.cancel();
        if let Some(a) = self.appending.take() {
            a.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(r) = self.running.take() {
            r.job.cancel();
        }
        if self.matcher.holds_work() || self.matcher.scan_flag().is_some() {
            self.matcher.new_file();
        }
        if let Some(i) = self.inserting.take() {
            i.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(o) = self.opening.take_if(|o| o.fresh) {
            o.cancel.store(true, Ordering::Relaxed);
            (self.wave_after_open, self.export_after_open) = (false, false);
        }
        // The take's own file stays in the recordings folder.
        self.integrating = None;
        self.making = None;
        self.rec.disarm();
        self.diag.cancel();
        self.stats.cancel();
        self.meters.cancel_scan();
        self.freq.cancel_scan();
        self.rack.drop_scan();
        self.mic = None;
    }

    /// Take the results of the scans that are otherwise read only while their panel is drawn, so
    /// a finished one is not named as running.
    pub(in crate::app) fn poll_hidden_scans(&mut self) {
        self.meters.poll();
        self.rack.poll_scan();
        if let Some(e) = &self.editor {
            self.freq.poll(e.history.current());
        }
    }
}
