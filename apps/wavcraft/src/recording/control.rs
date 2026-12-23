//! Recording transport controls: document punch-in, timed arming, pause/resume, and frame limits.

use std::sync::Arc;
use std::time::{Duration, Instant};

use wavcraft_core::DocState;
use wavcraft_core::doc::rec_edit::RecPlan;
use wavcraft_core::record::RecFormat;

use super::{Armed, IntoDoc, Punch, Recording};

impl Recording {
    /// Remember that the take now starting goes into the document (`plan`, checked by the caller).
    /// For a punch-in, `from` is where playback begins.
    pub fn set_into(&mut self, plan: RecPlan, base: Arc<DocState>, doc_id: u64, punch_from: Option<u64>, rate: u32) {
        let punch = punch_from.map(|from| Punch { from, began: Instant::now(), rate, open: false });
        self.into = Some(IntoDoc { plan, base, doc_id, punch });
    }

    pub fn going_into_doc(&self) -> Option<&IntoDoc> {
        self.into.as_ref()
    }

    /// The plan of the take that just stopped (or was never started), if it was going into the
    /// document.
    pub fn take_into(&mut self) -> Option<IntoDoc> {
        self.into.take()
    }

    /// A punch-in lets the input through once the playhead (`playing_at` when something plays,
    /// else a clock from where playback began) reaches the selection. Call it every frame.
    pub fn punch_tick(&mut self, playing_at: Option<usize>) {
        let (Some(a), Some(into)) = (self.active.as_ref(), self.into.as_mut()) else { return };
        let Some(p) = into.punch.as_mut().filter(|p| !p.open) else { return };
        let clock = p.from as f64 + p.began.elapsed().as_secs_f64() * f64::from(p.rate);
        let at = playing_at.map_or(clock, |x| x as f64);
        if at >= into.plan.selection.start as f64 {
            p.open = true;
            a.ring.set_paused(false);
            log::info!(target: "wavcraft", "punch-in: recording from the selection's start (playhead at frame {at:.0})");
        }
    }

    /// True while a punch-in is still playing its preroll.
    pub fn punch_waiting(&self) -> bool {
        self.into.as_ref().and_then(|i| i.punch.as_ref()).is_some_and(|p| !p.open)
    }

    pub fn is_armed(&self) -> bool {
        self.armed.is_some()
    }

    /// When the timed take that is waiting starts.
    pub fn armed_at(&self) -> Option<Instant> {
        self.armed.as_ref().map(|a| a.at)
    }

    /// Wait `delay` and then start (C028). The caller polls [`Recording::due`].
    pub fn arm(&mut self, want: RecFormat, delay: Duration, max_secs: Option<u64>) -> Result<(), String> {
        if self.active.is_some() || self.armed.is_some() {
            return Err("already recording or waiting to".to_string());
        }
        let fmt = want.validate()?;
        log::info!(target: "wavcraft", "recording armed: starts in {} s{}", delay.as_secs(), max_secs.map_or(String::new(), |m| format!(", stops after {m} s")));
        self.armed = Some(Armed { at: Instant::now() + delay, fmt, max_secs });
        Ok(())
    }

    /// Give up waiting for the start time. True when something was armed.
    pub fn disarm(&mut self) -> bool {
        self.armed.take().is_some()
    }

    /// The armed take when its time has come.
    pub fn due(&mut self) -> Option<(RecFormat, Option<u64>)> {
        if self.armed.as_ref().is_some_and(|a| Instant::now() >= a.at) {
            return self.armed.take().map(|a| {
                self.last_timed = Some((Instant::now().saturating_duration_since(a.at).as_millis() as u64, false));
                (a.fmt, a.max_secs)
            });
        }
        None
    }

    /// Pause (true) or resume (false) the take. Returns false when not recording or no change.
    pub fn set_paused(&mut self, pause: bool) -> bool {
        if self.punch_waiting() {
            return false;
        }
        let Some(a) = self.active.as_mut() else { return false };
        if a.ring.is_paused() == pause {
            return false;
        }
        a.ring.set_paused(pause);
        if pause {
            log::info!(target: "wavcraft", "recording paused at {} frames", a.ring.accepted_frames());
        } else {
            let at = a.ring.accepted_frames();
            a.resumes.push(at);
            log::info!(target: "wavcraft", "recording resumed at frame {at} of the file");
        }
        true
    }

    pub fn is_paused(&self) -> bool {
        self.active.as_ref().is_some_and(|a| a.ring.is_paused())
    }

    /// True once a timed take has recorded its maximum.
    pub fn max_reached(&self) -> bool {
        self.active.as_ref().is_some_and(|a| a.max_frames.is_some_and(|m| a.recorder.status().frames >= m))
    }
}
