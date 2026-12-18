//! Status bar readout text while recording or armed.

use std::time::Instant;

use wavcraft_core::doc::rec_edit::RecMode;
use wavcraft_core::take_readout::TakeStats;

use super::super::Recording;
use super::{clock, status_numbers};

impl Recording {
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
