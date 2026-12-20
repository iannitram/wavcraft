use soundcraft_model::time::{Range, Samples};

use crate::multitrack::MtError;

use super::err;

/// Seconds of lead-in played before the punch-in point when recording with punch on.
pub const DEFAULT_PREROLL_S: f64 = 2.0;

/// Punch in/out (f126, roadmap C039): a range on the session ruler, an on/off switch and a
/// pre-roll. Recording with punch on starts `preroll` before the range and the take is cut to
/// the range when it is placed, so nothing outside it is replaced.
///
/// SoundCraft's engine has the same idea (`Recording.punch`, `io::add_recording_in`); that
/// function works on its `Engine`, which WavCraft does not use, so [`clip_in_punch`] repeats its
/// arithmetic over the model (flagged in the PR, like f120's takes).
#[derive(Debug, Clone, PartialEq)]
pub struct Punch {
    pub range: Option<Range>,
    pub on: bool,
    pub preroll: Samples,
}

impl Punch {
    pub fn new(preroll: Samples) -> Punch {
        Punch { range: None, on: false, preroll }
    }

    /// Set the range (session frames); it must be at least one frame long.
    pub fn set(&mut self, from: Samples, to: Samples) -> Result<(), MtError> {
        if from < 0 || to <= from {
            return err("a punch range needs 0 <= in < out");
        }
        self.range = Some(Range::new(from, to));
        Ok(())
    }

    /// The range to punch, when punch is on and a range is set.
    pub fn active(&self) -> Option<Range> {
        if self.on { self.range } else { None }
    }

    /// Where recording starts for the active punch: `preroll` before the punch-in, not before 0.
    pub fn record_start(&self) -> Option<Samples> {
        self.active().map(|r| (r.start - self.preroll).max(0))
    }

    pub fn to_json(&self, rate: soundcraft_model::time::SampleRate) -> serde_json::Value {
        serde_json::json!({
            "on": self.on,
            "in": self.range.map(|r| rate.seconds(r.start)),
            "out": self.range.map(|r| rate.seconds(r.end)),
            "preroll": rate.seconds(self.preroll),
        })
    }
}

/// A take of `len` frames recorded from `start`, cut to `punch`: `(clip start, offset into the
/// take, clip length)`, or `None` when the take never reaches the range. Without a punch the
/// whole take.
pub fn clip_in_punch(start: Samples, len: Samples, punch: Option<Range>) -> Option<(Samples, Samples, Samples)> {
    match punch {
        None => Some((start, 0, len)),
        Some(p) => {
            let kept = Range::new(start, start + len).intersect(&p)?;
            if kept.is_empty() {
                return None;
            }
            Some((kept.start, kept.start - start, kept.len()))
        }
    }
}
