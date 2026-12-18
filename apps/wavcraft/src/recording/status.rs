//! Status bar text, control-channel STATE fields, and take clock/clip helpers.

use std::time::Instant;

use wavcraft_core::doc::rec_edit::RecMode;
use wavcraft_core::take_readout::{TakeStats, take_readout};

use super::monitor::MonStats;
use super::{Active, Recording};

/// `1:02:03` or `4:05` for a number of seconds.
pub(super) fn clock(secs: u64) -> String {
    if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60) } else { format!("{}:{:02}", secs / 60, secs % 60) }
}

/// The status bar's take numbers, as text: `warn` is the dropped-frames warning with its
/// separator (empty when nothing was dropped), the others are `take_readout`'s texts.
pub(super) struct StatusNumbers {
    pub(super) warn: String,
    pub(super) elapsed: String,
    pub(super) size: String,
    pub(super) left: String,
}

/// The status bar's take numbers, from `take_readout`.
pub(super) fn status_numbers(stats: &TakeStats) -> StatusNumbers {
    let readout = take_readout(stats);
    let lost_ms = stats.dropped_frames.saturating_mul(1000) / u64::from(stats.rate.max(1));
    let warn = if stats.dropped_frames > 0 { format!("⚠ DROPPED {} frames ({lost_ms} ms) · ", readout.dropped) } else { String::new() };
    StatusNumbers { warn, elapsed: readout.elapsed, size: readout.size, left: readout.left }
}

/// Whether a peak magnitude counts as clipped (unified with `wavcraft_core::stats::CLIP_LEVEL`).
pub(super) fn sample_clips(peak: f32) -> bool {
    peak.is_finite() && peak >= wavcraft_core::stats::CLIP_LEVEL
}

impl Recording {
    /// Whole seconds until an armed take starts, else -1.
    fn armed_in(&self) -> i64 {
        self.armed.as_ref().map_or(-1, |a| a.at.saturating_duration_since(Instant::now()).as_secs() as i64)
    }

    /// ` rec_late_ms=<n> rec_start_busy=<0|1>` for the last timed start, `-1 -1` before any.
    fn timed_fields(&self) -> String {
        match self.last_timed {
            Some((late, busy)) => format!(" rec_late_ms={late} rec_start_busy={}", u8::from(busy)),
            None => " rec_late_ms=-1 rec_start_busy=-1".to_string(),
        }
    }

    /// Seconds of recording that fit in the free space, if known.
    fn left_secs(a: &Active) -> Option<u64> {
        a.free.map(|f| f / a.recorder.format().bytes_per_second().max(1))
    }

    /// ` recording=<0|1> …` for the control channel's STATE (before ` undo=`).
    pub fn state_fields(&self) -> String {
        match &self.active {
            None => format!(
                " recording=0 rec_frames=0 rec_bytes=0 rec_dropped=0 rec_left_s=-1 rec_paused=0 rec_resumes=0 rec_max_s=-1 rec_armed={} rec_mode=none rec_target=- rec_gate=-1{} rec_offset_ms={} rec_offset_frames={}{}",
                self.armed_in(),
                self.last_monitor.fields(),
                self.last_offset.map_or(-1, |o| i64::from(o.0)),
                self.last_offset.map_or(-1, |o| o.1 as i64),
                self.timed_fields()
            ),
            Some(a) => {
                let s = a.recorder.status();
                let left = Self::left_secs(a).map_or(-1, |l| l.min(i64::MAX as u64) as i64);
                format!(
                    " recording=1 rec_frames={} rec_bytes={} rec_dropped={} rec_left_s={left} rec_paused={} rec_resumes={} rec_resume_at={} rec_max_s={} rec_armed=-1 rec_rate={} rec_ch={} rec_bits={} rec_mode={} rec_target={} rec_gate={}{} rec_inputs={} rec_offset_ms=-1 rec_offset_frames=-1{}",
                    s.frames,
                    s.file_bytes,
                    s.dropped_frames,
                    u8::from(a.ring.is_paused()),
                    a.resumes.len(),
                    if a.resumes.is_empty() { "-".to_string() } else { a.resumes.iter().map(u64::to_string).collect::<Vec<_>>().join(",") },
                    a.max_frames.map_or(-1, |m| (m / u64::from(a.recorder.format().rate.max(1))) as i64),
                    a.recorder.format().rate,
                    a.recorder.format().channels,
                    a.recorder.format().bits,
                    self.into.as_ref().map_or("none", |i| i.plan.mode.name()),
                    self.into.as_ref().map_or("-", |i| i.plan.target.name()),
                    self.into.as_ref().and_then(|i| i.punch.as_ref()).map_or(-1, |p| i64::from(p.open)),
                    a.monitor.as_ref().map_or(MonStats::default(), MonStats::of).fields(),
                    a.recorder.format().inputs_text(),
                    self.timed_fields()
                )
            }
        }
    }

    /// The status bar while recording: (text, whether something is wrong or clipping).
    pub fn status_text(&self) -> Option<(String, bool)> {
        if let Some(w) = &self.armed {
            let secs = w.at.saturating_duration_since(Instant::now()).as_secs();
            return Some((format!("Recording starts in {} (Cancel to give up)", clock(secs)), false));
        }
        let a = self.active.as_ref()?;
        let (peak, clipped) = self.meter()?;
        let (s, fmt) = (a.recorder.status(), a.recorder.format());
        let nums = status_numbers(&TakeStats {
            frames: s.frames,
            rate: fmt.rate,
            channels: fmt.channels,
            bits: fmt.bits,
            file_bytes: s.file_bytes,
            free_bytes: a.free,
            dropped_frames: s.dropped_frames,
        });
        let db = if peak > 0.0 { format!("{:.1} dB", 20.0 * peak.log10()) } else { "-inf dB".to_string() };
        let state = match self.into.as_ref() {
            Some(i) if self.punch_waiting() => {
                format!("PUNCH-IN: playing the preroll, records from the selection's start ({})", i.plan.target.name())
            }
            Some(i) => format!("{} {}", if i.plan.mode == RecMode::Punch { "● PUNCH-IN" } else { "● REC into the file" }, i.plan.target.name()),
            None if a.ring.is_paused() => "❚❚ PAUSED".to_string(),
            None => "● REC".to_string(),
        };
        let state = if a.monitor.as_ref().is_some_and(|m| m.audible) { format!("{state} (monitoring)") } else { state };
        let limit = a.max_frames.map_or(String::new(), |m| format!(" of {}", clock(m / u64::from(fmt.rate.max(1)))));
        let mut text = format!(
            "{}{state} {}{limit} · {} · {} left on disk · peak {db}{} · {} Hz {} ch {}-bit{} · {}",
            nums.warn,
            nums.elapsed,
            nums.size,
            nums.left,
            if clipped { " CLIP" } else { "" },
            fmt.rate,
            fmt.channels,
            fmt.bits,
            if fmt.inputs != 0 { format!(" (inputs {})", fmt.inputs_text()) } else { String::new() },
            a.device
        );
        if let Some(e) = s.error {
            text = format!("{text} · {e}");
        }
        Some((text, clipped || s.dropped_frames > 0))
    }
}
