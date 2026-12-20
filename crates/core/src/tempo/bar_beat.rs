//! Formatting and parsing of `bar:beat.tick` positions for [`Tempo`].

use soundcraft_time::{BarBeat, SampleRate, TempoMap};

use super::doc_tempo::{MAX_PARSE_SECONDS, Tempo};

impl Tempo {
    /// `frame` at `rate` as `bar:beat.tick`.
    pub fn format(&self, frame: usize, rate: u32) -> String {
        match (self.map(), SampleRate::new(rate)) {
            (Some(map), Ok(sr)) => Self::text(&map, map.samples_to_ticks(i64::try_from(frame).unwrap_or(i64::MAX), sr)),
            _ => "1:1.000".to_string(),
        }
    }

    /// The ruler label at `seconds`.
    pub fn format_tick(&self, seconds: f64, rate: u32) -> String {
        self.format((seconds.max(0.0) * f64::from(rate)).round() as usize, rate)
    }

    fn text(map: &TempoMap, tick: i64) -> String {
        let bb = map.bar_beat_at_tick(tick.max(0));
        format!("{}:{}.{:03}", bb.bar, bb.beat, bb.tick)
    }

    /// The first frame whose time reads as `text` (`bar:beat.tick`; `bar:beat` and `bar` also
    /// read, with the missing parts at their start), or `None` when `text` is not a time or the
    /// beat or tick is past the end of its bar or beat.
    pub fn parse(&self, text: &str, rate: u32) -> Option<usize> {
        let map = self.map()?;
        let sr = SampleRate::new(rate).ok()?;
        let (bar_beat, tick) = match text.trim().split_once('.') {
            Some((b, t)) if !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit()) => (b, t.parse::<i64>().ok()?),
            Some(_) => return None,
            None => (text.trim(), 0),
        };
        let (bar, beat) = match bar_beat.split_once(':') {
            Some((a, b)) => (a, b),
            None => (bar_beat, "1"),
        };
        let digits = |s: &str| (!s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())).then(|| s.parse::<i64>().ok()).flatten();
        let (bar, beat) = (digits(bar)?, digits(beat)?);
        let meter = map.meter_at_tick(0);
        if bar < 1 || beat < 1 || beat > i64::from(self.numerator) || tick >= meter.ticks_per_beat() {
            return None;
        }
        // Refuse a time past the longest a document can be, before any arithmetic can overflow.
        if (bar - 1) as f64 * self.bar_seconds() > MAX_PARSE_SECONDS {
            return None;
        }
        let want = map.tick_at_bar_beat(BarBeat { bar, beat, tick });
        let mut f = map.tick_to_samples(want, sr).max(0);
        while f > 0 && map.samples_to_ticks(f - 1, sr) >= want {
            f -= 1;
        }
        while map.samples_to_ticks(f, sr) < want {
            f += 1;
        }
        usize::try_from(f).ok()
    }
}
