//! Control-channel `STATE` fields for the active or armed recording.

use std::time::Instant;

use super::super::monitor::MonStats;
use super::super::{Active, Recording};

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
}
