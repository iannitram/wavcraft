use crate::smpte::{CUSTOM_DEFAULT_FPS, SmpteRate};
use crate::tempo::Tempo;

/// How times are written (View › Time Display). Roadmap A099 and A098.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeFormat {
    /// `m:ss.mmm` / `h:mm:ss.mmm` ([`format_time`]).
    #[default]
    Decimal,
    /// `m:ss` with only the fraction digits that are needed (`1:02.5`, `0:03`).
    Compact,
    /// The frame (sample) number.
    Samples,
    /// SMPTE `hh:mm:ss:ff` at 24 frames a second.
    Smpte24,
    /// SMPTE at 25 frames a second.
    Smpte25,
    /// SMPTE at 29.97 frames a second, drop-frame (`hh:mm:ss;ff`).
    Smpte2997Df,
    /// SMPTE at 29.97 frames a second, non-drop.
    Smpte2997Ndf,
    /// SMPTE at 30 frames a second.
    Smpte30,
    /// SMPTE at 59.94 frames a second.
    Smpte5994,
    /// `hh:mm:ss:ff` at a whole rate the user sets, 2 to 1000 frames a second (A102).
    Custom(u16),
    /// Compact Disc `mm:ss:ff` at 75 frames a second (A103).
    Cd75,
    /// `bar:beat.tick` at the document's tempo and time signature ([`Tempo`]). Roadmap A101.
    BarsBeats,
}

impl TimeFormat {
    /// Every format once; `Custom` carries the default rate (the settings file keeps the user's).
    pub const ALL: [TimeFormat; 12] = [
        TimeFormat::Decimal,
        TimeFormat::Compact,
        TimeFormat::Samples,
        TimeFormat::Smpte24,
        TimeFormat::Smpte25,
        TimeFormat::Smpte2997Df,
        TimeFormat::Smpte2997Ndf,
        TimeFormat::Smpte30,
        TimeFormat::Smpte5994,
        TimeFormat::Custom(CUSTOM_DEFAULT_FPS),
        TimeFormat::Cd75,
        TimeFormat::BarsBeats,
    ];

    /// The SMPTE rate, for the SMPTE formats.
    pub fn smpte(self) -> Option<SmpteRate> {
        match self {
            TimeFormat::Smpte24 => Some(SmpteRate::Fps24),
            TimeFormat::Smpte25 => Some(SmpteRate::Fps25),
            TimeFormat::Smpte2997Df => Some(SmpteRate::Fps2997Df),
            TimeFormat::Smpte2997Ndf => Some(SmpteRate::Fps2997Ndf),
            TimeFormat::Smpte30 => Some(SmpteRate::Fps30),
            TimeFormat::Smpte5994 => Some(SmpteRate::Fps5994),
            TimeFormat::Custom(n) => Some(SmpteRate::Custom(n)),
            TimeFormat::Cd75 => Some(SmpteRate::Cd75),
            _ => None,
        }
    }

    /// Snap `frame` to the nearest frame boundary of this format (A128): only the SMPTE formats
    /// have frames; any other format returns `frame` unchanged. Kept at or below `total`.
    /// The snapping switch (`snap.rs`, PR #95) calls this when it is on and the display is SMPTE.
    pub fn snap_to_frame(self, frame: usize, sample_rate: u32, total: usize) -> usize {
        self.smpte().map_or(frame, |r| r.snap(frame, sample_rate, total))
    }

    /// The name used in the settings file, the control channel and action names.
    pub fn name(self) -> &'static str {
        match self {
            TimeFormat::Decimal => "decimal",
            TimeFormat::Compact => "compact",
            TimeFormat::Samples => "samples",
            TimeFormat::Smpte24 => "smpte_24",
            TimeFormat::Smpte25 => "smpte_25",
            TimeFormat::Smpte2997Df => "smpte_2997df",
            TimeFormat::Smpte2997Ndf => "smpte_2997ndf",
            TimeFormat::Smpte30 => "smpte_30",
            TimeFormat::Smpte5994 => "smpte_5994",
            TimeFormat::Custom(_) => "custom",
            TimeFormat::Cd75 => "cd75",
            TimeFormat::BarsBeats => "bars_beats",
        }
    }

    /// The menu text.
    pub fn menu(self) -> &'static str {
        match self {
            TimeFormat::Decimal => "Decimal (mm:ss.ddd)",
            TimeFormat::Compact => "Compact",
            TimeFormat::Samples => "Samples",
            TimeFormat::Smpte24 => "SMPTE 24 fps",
            TimeFormat::Smpte25 => "SMPTE 25 fps",
            TimeFormat::Smpte2997Df => "SMPTE 29.97 fps drop",
            TimeFormat::Smpte2997Ndf => "SMPTE 29.97 fps non-drop",
            TimeFormat::Smpte30 => "SMPTE 30 fps",
            TimeFormat::Smpte5994 => "SMPTE 59.94 fps",
            TimeFormat::Custom(_) => "Custom frame rate…",
            TimeFormat::Cd75 => "Compact Disc (mm:ss:ff, 75 fps)",
            TimeFormat::BarsBeats => "Bars and Beats",
        }
    }

    /// The menu text with the rate a custom format is set to.
    pub fn menu_with_rate(self) -> String {
        match self {
            TimeFormat::Custom(n) => format!("Custom frame rate ({n} fps)…"),
            other => other.menu().to_string(),
        }
    }

    pub fn from_name(name: &str) -> Option<TimeFormat> {
        let name = name.trim();
        // "smpte30" is how the 30 fps format was written before the other rates came.
        let name = if name == "smpte30" { "smpte_30" } else { name };
        TimeFormat::ALL.into_iter().find(|f| f.name() == name)
    }

    /// `frame` at `sample_rate` in this format.
    pub fn format(self, frame: usize, sample_rate: u32) -> String {
        self.format_with(frame, sample_rate, &Tempo::default())
    }

    /// [`format`](Self::format) with the document's tempo for Bars and Beats.
    pub fn format_with(self, frame: usize, sample_rate: u32, tempo: &Tempo) -> String {
        match self {
            TimeFormat::BarsBeats => tempo.format(frame, sample_rate),
            TimeFormat::Decimal => format_time(frame, sample_rate),
            TimeFormat::Compact => compact(frame, sample_rate),
            TimeFormat::Samples => frame.to_string(),
            _ => self.smpte().map_or_else(String::new, |r| r.format(frame, sample_rate)),
        }
    }

    /// A ruler tick at `seconds`, exact for that format (a tick is not rounded through a frame).
    pub fn format_tick(self, seconds: f64, sample_rate: u32) -> String {
        self.format_tick_with(seconds, sample_rate, &Tempo::default())
    }

    /// [`format_tick`](Self::format_tick) with the document's tempo for Bars and Beats.
    pub fn format_tick_with(self, seconds: f64, sample_rate: u32, tempo: &Tempo) -> String {
        let seconds = seconds.max(0.0);
        match self {
            TimeFormat::BarsBeats => tempo.format_tick(seconds, sample_rate),
            TimeFormat::Decimal => format_time((seconds * 1000.0).round() as usize, 1000),
            TimeFormat::Compact => compact((seconds * 1000.0).round() as usize, 1000),
            TimeFormat::Samples => ((seconds * f64::from(sample_rate)).round() as usize).to_string(),
            _ => self.smpte().map_or_else(String::new, |r| r.format_seconds(seconds)),
        }
    }

    /// The frame a typed time means, or `None` if it does not read in this format. The frame is
    /// the first one whose formatted time is the typed one, so `parse(format(f))` formats the
    /// same as `f`. Decimal and Compact take `[h:]m:ss[.fff]` or plain seconds (`12.5`); SMPTE
    /// takes `[[hh:]mm:]ss:ff` (`;` also separates the frames).
    pub fn parse(self, text: &str, sample_rate: u32) -> Option<usize> {
        self.parse_with(text, sample_rate, &Tempo::default())
    }

    /// [`parse`](Self::parse) with the document's tempo for Bars and Beats (`bar:beat.tick`).
    pub fn parse_with(self, text: &str, sample_rate: u32, tempo: &Tempo) -> Option<usize> {
        let text = text.trim();
        let rate = u64::from(sample_rate);
        if text.is_empty() || rate == 0 {
            return None;
        }
        let frames = match self {
            TimeFormat::BarsBeats => return tempo.parse(text, sample_rate),
            TimeFormat::Samples => text.replace([',', '_'], "").parse::<u64>().ok()?,
            TimeFormat::Decimal | TimeFormat::Compact => {
                let (whole, frac) = match text.split_once('.') {
                    Some((w, f)) => (w, f),
                    None => (text, ""),
                };
                if !frac.bytes().all(|b| b.is_ascii_digit()) || (text.contains('.') && frac.is_empty()) {
                    return None;
                }
                let ms: u64 = format!("{frac:0<3}")[..3].parse().ok()?;
                let secs = clock(whole)?;
                // First frame at or after the instant (see the doc above).
                secs.checked_mul(rate)?.checked_add((ms * rate).div_ceil(1000))?
            }
            _ => return self.smpte()?.parse(text, sample_rate),
        };
        usize::try_from(frames).ok()
    }
}

/// `[[h:]m:]s` as seconds; a field after the first must be under 60.
fn clock(text: &str) -> Option<u64> {
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() > 3 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let mut secs = 0u64;
    for (i, p) in parts.iter().enumerate() {
        let v: u64 = p.parse().ok()?;
        if i > 0 && v >= 60 {
            return None;
        }
        secs = secs.checked_mul(60)?.checked_add(v)?;
    }
    Some(secs)
}

fn compact(frame: usize, sample_rate: u32) -> String {
    let full = format_time(frame, sample_rate);
    let trimmed = full.trim_end_matches('0');
    trimmed.trim_end_matches('.').to_string()
}

impl TimeFormat {
    /// How many frames one step of the digit group under character `char_idx` of `text` (a time
    /// written in this format) is worth, for scrubbing by dragging (roadmap A105). Decimal and
    /// Compact: hours, minutes, seconds, then the fraction (a fraction digit group of n digits
    /// steps by 10^(3-n) ms). SMPTE: hours, minutes, seconds, frames. Samples: the one digit
    /// (steps by its power of ten). `None` when `text` has no digit there or the rate is 0. At
    /// least 1 frame.
    pub fn unit_at(self, text: &str, char_idx: usize, sample_rate: u32) -> Option<usize> {
        self.unit_at_with(text, char_idx, sample_rate, &Tempo::default())
    }

    /// [`unit_at`](Self::unit_at) with the document's tempo for Bars and Beats: a bar, a beat or
    /// one tick at that tempo.
    pub fn unit_at_with(self, text: &str, char_idx: usize, sample_rate: u32, tempo: &Tempo) -> Option<usize> {
        let rate = u64::from(sample_rate);
        let chars: Vec<char> = text.chars().collect();
        if rate == 0 || chars.is_empty() {
            return None;
        }
        let idx = char_idx.min(chars.len() - 1);
        // A separator under the pointer belongs to the group on its right, then on its left.
        let idx = if chars[idx].is_ascii_digit() {
            idx
        } else {
            (idx + 1..chars.len()).find(|i| chars[*i].is_ascii_digit()).or_else(|| (0..idx).rev().find(|i| chars[*i].is_ascii_digit()))?
        };
        if self == TimeFormat::BarsBeats {
            let is_sep = |c: &char| matches!(c, ':' | '.');
            let group_start = (0..=idx).rev().find(|i| is_sep(&chars[*i])).map_or(0, |i| i + 1);
            let secs = f64::from(sample_rate);
            let frames = match group_start.checked_sub(1).map(|i| chars[i]) {
                // The tick: a beat is 960 * 4 / denominator ticks.
                Some('.') => {
                    let ticks_per_beat = 960.0 * 4.0 / f64::from(tempo.denominator.max(1));
                    (tempo.beat_seconds() * secs / ticks_per_beat).round().max(1.0)
                }
                Some(':') => (tempo.beat_seconds() * secs).round().max(1.0),
                _ => (tempo.bar_seconds() * secs).round().max(1.0),
            };
            return usize::try_from(frames as u64).ok();
        }
        if self == TimeFormat::Samples {
            let from_right = chars[idx + 1..].iter().filter(|c| c.is_ascii_digit()).count() as u32;
            return usize::try_from(10u64.checked_pow(from_right)?).ok();
        }
        let is_sep = |c: &char| matches!(c, ':' | ';' | '.');
        let group_start = (0..=idx).rev().find(|i| is_sep(&chars[*i])).map_or(0, |i| i + 1);
        let group_end = (idx..chars.len()).find(|i| is_sep(&chars[*i])).unwrap_or(chars.len());
        let has_fraction = matches!(self, TimeFormat::Decimal | TimeFormat::Compact) && chars.contains(&'.');
        let sep_before = group_start.checked_sub(1).map(|i| chars[i]);
        let seps_after = chars[group_end..].iter().filter(|c| is_sep(c)).count();
        let frames = if sep_before == Some('.') {
            let digits = group_end - group_start;
            let ms = 10u64.pow(3u32.saturating_sub(digits as u32));
            rate * ms / 1000
        } else {
            // Position among the whole-number groups, from the right (0 = the last one).
            let unit_secs = |from_right: usize| 60u64.pow(from_right.min(2) as u32);
            match self.smpte() {
                // The frame group: one frame of this format's rate (at least 1 sample).
                Some(r) if seps_after == 0 => ((f64::from(sample_rate) * r.frame_seconds()).round() as u64).max(1),
                Some(_) => rate * unit_secs(seps_after - 1),
                None => rate * unit_secs(seps_after - usize::from(has_fraction)),
            }
        };
        usize::try_from(frames.max(1)).ok()
    }

    /// `frame` moved by `steps` of `unit` frames, kept in `0..=total`.
    pub fn scrub(frame: usize, steps: i64, unit: usize, total: usize) -> usize {
        let moved = frame as i128 + i128::from(steps) * unit as i128;
        moved.clamp(0, total as i128) as usize
    }

    /// The smallest "round" ruler step, in seconds, that is at least `min_seconds`, in this
    /// format's own units: samples in 1-2-5 steps, SMPTE frames below a second, else seconds
    /// (A107).
    pub fn tick_step(self, min_seconds: f64, sample_rate: u32) -> f64 {
        self.tick_step_with(min_seconds, sample_rate, &Tempo::default())
    }

    /// [`tick_step`](Self::tick_step) with the document's tempo for Bars and Beats: sixty-fourths
    /// of a beat up to a beat, then 1, 2, 4 ... bars.
    pub fn tick_step_with(self, min_seconds: f64, sample_rate: u32, tempo: &Tempo) -> f64 {
        let rate = f64::from(sample_rate.max(1));
        match self {
            TimeFormat::BarsBeats => {
                let (beat, bar) = (tempo.beat_seconds(), tempo.bar_seconds());
                let mut candidates: Vec<f64> = [64.0, 32.0, 16.0, 8.0, 4.0, 2.0, 1.0].iter().map(|d| beat / d).collect();
                candidates.extend((0..20).map(|k| bar * f64::from(1u32 << k)));
                candidates.into_iter().find(|s| *s >= min_seconds).unwrap_or(bar * 1_048_576.0)
            }
            TimeFormat::Samples => {
                let min_frames = (min_seconds * rate).max(1.0);
                let mut decade = 1.0f64;
                loop {
                    if let Some(m) = [1.0, 2.0, 5.0].iter().map(|m| m * decade).find(|f| *f >= min_frames) {
                        return m / rate;
                    }
                    decade *= 10.0;
                }
            }
            TimeFormat::Decimal | TimeFormat::Compact => seconds_step(min_seconds),
            _ => {
                // SMPTE: whole frames below a second.
                const FRAMES: [f64; 5] = [1.0, 2.0, 5.0, 10.0, 15.0];
                let frame = self.smpte().map_or(1.0 / 30.0, |r| r.frame_seconds());
                FRAMES.iter().map(|f| f * frame).find(|s| *s >= min_seconds).unwrap_or_else(|| seconds_step(min_seconds.max(1.0)))
            }
        }
    }

    /// How many equal parts the fine (minor) ticks cut a labelled step of `step_seconds` into:
    /// 1 when it cannot be cut into whole units of the format (one sample, one SMPTE frame).
    pub fn subdivisions(self, step_seconds: f64, sample_rate: u32) -> u32 {
        self.subdivisions_with(step_seconds, sample_rate, &Tempo::default())
    }

    /// [`subdivisions`](Self::subdivisions) with the document's tempo for Bars and Beats: a bar
    /// cuts into its beats, a beat into quarters, a double bar in halves.
    pub fn subdivisions_with(self, step_seconds: f64, sample_rate: u32, tempo: &Tempo) -> u32 {
        if self == TimeFormat::BarsBeats {
            let near = |a: f64, b: f64| (a - b).abs() <= b.abs() * 1e-6 + 1e-12;
            let (beat, bar) = (tempo.beat_seconds(), tempo.bar_seconds());
            return if near(step_seconds, bar) {
                tempo.numerator.max(1)
            } else if step_seconds > bar {
                2
            } else if near(step_seconds, beat) {
                4
            } else if near(step_seconds, 2.0 * beat) {
                2
            } else {
                1
            };
        }
        let rate = f64::from(sample_rate.max(1));
        let near = |a: f64, b: f64| (a - b).abs() <= b.abs() * 1e-6 + 1e-12;
        // The 1-2-5 ladder below a decade: 1 -> 5 parts, 2 -> 2, 5 -> 5.
        let ladder = |units: f64| -> u32 {
            let decade = 10f64.powf(units.log10().floor());
            let m = units / decade;
            if near(m, 2.0) { 2 } else { 5 }
        };
        let whole_seconds = |s: f64| -> u32 {
            match s {
                s if s < 10.0 => ladder(s),
                s if near(s, 10.0) => 5,
                s if near(s, 30.0) => 3,
                s if near(s, 60.0) => 6,
                s if near(s, 120.0) => 4,
                s if near(s, 300.0) => 5,
                s if near(s, 600.0) => 5,
                s if near(s, 1800.0) => 6,
                _ => 6,
            }
        };
        match self {
            TimeFormat::Samples => {
                let frames = (step_seconds * rate).round();
                if frames < 2.0 { 1 } else { ladder(frames) }
            }
            _ if step_seconds < 1.0 - 1e-9 && self.smpte().is_some() => {
                let frame = self.smpte().map_or(1.0 / 30.0, |r| r.frame_seconds());
                match (step_seconds / frame).round() as u32 {
                    2 => 2,
                    5 => 5,
                    10 => 5,
                    15 => 3,
                    _ => 1,
                }
            }
            _ => whole_seconds(step_seconds),
        }
    }
}

/// The smallest "round" number of seconds that is at least `min_seconds`.
fn seconds_step(min_seconds: f64) -> f64 {
    const STEPS: [f64; 19] = [0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0];
    STEPS.iter().copied().find(|s| *s >= min_seconds).unwrap_or(3600.0)
}

/// `frame` at `sample_rate` as `m:ss.mmm`, or `h:mm:ss.mmm` from one hour up.
pub fn format_time(frame: usize, sample_rate: u32) -> String {
    if sample_rate == 0 {
        return "0:00.000".to_string();
    }
    let rate = u64::from(sample_rate);
    let frame = frame as u64;
    let ms = (frame % rate) * 1000 / rate;
    let secs = frame / rate;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}.{ms:03}") } else { format!("{m}:{s:02}.{ms:03}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: usize = 48_000 * 3600;

    #[test]
    fn formats_read_as_documented() {
        let r = 48_000;
        let at = 3723 * r + r / 2; // 1:02:03.500
        assert_eq!(TimeFormat::Decimal.format(at, r as u32), "1:02:03.500");
        assert_eq!(TimeFormat::Compact.format(at, r as u32), "1:02:03.5");
        assert_eq!(TimeFormat::Compact.format(3 * r, r as u32), "0:03");
        assert_eq!(TimeFormat::Compact.format(0, r as u32), "0:00");
        assert_eq!(TimeFormat::Compact.format(62 * r, r as u32), "1:02");
        assert_eq!(TimeFormat::Samples.format(at, r as u32), at.to_string());
        assert_eq!(TimeFormat::Smpte30.format(at, r as u32), "01:02:03:15");
        assert_eq!(TimeFormat::Smpte30.format(0, 0), "00:00:00:00");
        assert_eq!(TimeFormat::Smpte30.format(r - 1, r as u32), "00:00:00:29");
    }

    #[test]
    fn what_is_formatted_parses_back_to_the_same_text() {
        for rate in [8000u32, 22_050, 44_100, 48_000, 96_000] {
            for frame in [0usize, 1, 7, 441, 999, 1000, 4410, rate as usize - 1, rate as usize, 12_345_678, 3600 * rate as usize + 17] {
                for fmt in TimeFormat::ALL {
                    let text = fmt.format(frame, rate);
                    let back = fmt.parse(&text, rate).unwrap_or_else(|| panic!("{fmt:?} {text:?} did not parse"));
                    assert_eq!(fmt.format(back, rate), text, "{fmt:?} at {rate} Hz, frame {frame}");
                    assert!(back <= frame, "{fmt:?}: the parsed frame is the first with that text");
                    if fmt == TimeFormat::Samples {
                        assert_eq!(back, frame);
                    }
                }
            }
        }
    }

    #[test]
    fn typed_times_in_each_format() {
        let r = 48_000;
        assert_eq!(TimeFormat::Decimal.parse("1:02.5", r), Some(62 * 48_000 + 24_000));
        assert_eq!(TimeFormat::Decimal.parse("12.25", r), Some(12 * 48_000 + 12_000));
        assert_eq!(TimeFormat::Decimal.parse("90", r), Some(90 * 48_000));
        assert_eq!(TimeFormat::Compact.parse("1:00:00", r), Some(HOUR));
        assert_eq!(TimeFormat::Samples.parse("1,000", r), Some(1000));
        assert_eq!(TimeFormat::Smpte30.parse("00:00:01:15", r), Some(48_000 + 24_000));
        assert_eq!(TimeFormat::Smpte30.parse("1:15", r), Some(48_000 + 24_000));
        assert_eq!(TimeFormat::Smpte30.parse("00:00:01;15", r), Some(72_000));
        for bad in ["", "abc", "1:2:3:4:5", "1:75.0", "-3", "1.", ".5x", "1::2"] {
            assert_eq!(TimeFormat::Decimal.parse(bad, r), None, "{bad:?}");
        }
        assert_eq!(TimeFormat::Smpte30.parse("00:00:01:30", r), None, "frame 30 does not exist at 30 fps");
        assert_eq!(TimeFormat::Smpte30.parse("5", r), None);
        assert_eq!(TimeFormat::Samples.parse("1.5", r), None);
        assert_eq!(TimeFormat::Decimal.parse("1", 0), None);
    }

    #[test]
    fn ticks_are_exact_in_each_format() {
        assert_eq!(TimeFormat::Decimal.format_tick(3723.5, 44_100), "1:02:03.500");
        assert_eq!(TimeFormat::Compact.format_tick(0.5, 44_100), "0:00.5");
        assert_eq!(TimeFormat::Samples.format_tick(0.5, 44_100), "22050");
        assert_eq!(TimeFormat::Smpte30.format_tick(1.0 / 3.0, 44_100), "00:00:00:10");
        assert_eq!(TimeFormat::Smpte30.format_tick(2.0, 44_100), "00:00:02:00");
    }

    #[test]
    fn the_smpte_formats_read_and_snap() {
        let r = 48_000;
        assert_eq!(TimeFormat::Smpte2997Df.format(1800 * 1001 * 48 / 30, r), "00:01:00;02");
        assert_eq!(TimeFormat::Smpte2997Df.parse("00:00:59;29", r).map(|f| TimeFormat::Smpte2997Df.format(f, r)), Some("00:00:59;29".into()));
        assert_eq!(TimeFormat::Smpte25.snap_to_frame(2900, r, 1_000_000), 3840);
        assert_eq!(TimeFormat::Decimal.snap_to_frame(2900, r, 1_000_000), 2900, "only SMPTE has frames");
        assert_eq!(TimeFormat::from_name("smpte30"), Some(TimeFormat::Smpte30), "the old settings spelling");
    }

    #[test]
    fn custom_and_cd_formats_read_snap_and_name_themselves() {
        let r = 44_100;
        let c = TimeFormat::Custom(1000);
        assert_eq!(c.format(r as usize, r), "00:00:01:000");
        assert_eq!(c.parse("00:00:00:999", r).map(|f| c.format(f, r)), Some("00:00:00:999".into()));
        assert_eq!(c.parse("00:00:00:1000", r), None);
        let two = TimeFormat::Custom(2);
        assert_eq!(two.parse("00:00:01:01", r), Some(r as usize * 3 / 2));
        assert_eq!(two.parse("00:00:00:02", r), None);
        assert_eq!(TimeFormat::Cd75.format(588 * 75 * 61 + 5, r), "01:01:00");
        assert_eq!(TimeFormat::Cd75.format_tick(61.0, r), "01:01:00");
        assert_eq!(TimeFormat::Cd75.snap_to_frame(300, r, 10_000), 588);
        assert_eq!(TimeFormat::Custom(75).snap_to_frame(300, r, 10_000), 588, "75 fps custom is the CD grid");
        assert_eq!(TimeFormat::from_name("custom"), Some(TimeFormat::Custom(48)));
        assert_eq!(TimeFormat::from_name("cd75"), Some(TimeFormat::Cd75));
        assert_eq!(TimeFormat::Custom(30).menu_with_rate(), "Custom frame rate (30 fps)…");
    }

    #[test]
    fn format_names_round_trip() {
        for f in TimeFormat::ALL {
            assert_eq!(TimeFormat::from_name(f.name()), Some(f));
        }
        assert_eq!(TimeFormat::from_name("nope"), None);
    }

    #[test]
    fn digit_groups_scrub_by_their_unit() {
        let r = 48_000u32;
        // "1:02:03.500": h at 0, m at 2-3, s at 5-6, ms at 8-10.
        let t = "1:02:03.500";
        assert_eq!(TimeFormat::Decimal.unit_at(t, 0, r), Some(3600 * 48_000));
        assert_eq!(TimeFormat::Decimal.unit_at(t, 3, r), Some(60 * 48_000));
        assert_eq!(TimeFormat::Decimal.unit_at(t, 5, r), Some(48_000));
        assert_eq!(TimeFormat::Decimal.unit_at(t, 9, r), Some(48));
        assert_eq!(TimeFormat::Decimal.unit_at(t, 4, r), Some(48_000), "a separator belongs to the group on its right");
        assert_eq!(TimeFormat::Decimal.unit_at("1:02.5", 5, r), Some(4800), "one fraction digit is tenths");
        assert_eq!(TimeFormat::Decimal.unit_at("0:03", 3, r), Some(48_000), "no fraction: the last group is seconds");
        assert_eq!(TimeFormat::Compact.unit_at("0:03", 0, r), Some(60 * 48_000));
        assert_eq!(TimeFormat::Smpte30.unit_at("01:02:03:15", 10, r), Some(1600));
        assert_eq!(TimeFormat::Smpte30.unit_at("01:02:03:15", 7, r), Some(48_000));
        assert_eq!(TimeFormat::Smpte30.unit_at("01:02:03:15", 1, r), Some(3600 * 48_000));
        assert_eq!(TimeFormat::Smpte25.unit_at("01:02:03:15", 10, r), Some(1920), "one frame at 25 fps");
        assert_eq!(TimeFormat::Samples.unit_at("123456", 5, r), Some(1));
        assert_eq!(TimeFormat::Samples.unit_at("123456", 2, r), Some(1000));
        assert_eq!(TimeFormat::Decimal.unit_at("", 0, r), None);
        assert_eq!(TimeFormat::Decimal.unit_at(t, 0, 0), None);
        assert_eq!(TimeFormat::Decimal.unit_at(t, 99, r), Some(48), "past the end is the last group");
    }

    #[test]
    fn bars_and_beats_scrub_at_the_tempo() {
        let r = 48_000u32;
        // "2:3.480": the bar at 0, the beat at 2, the tick group at 4 to 6.
        let t = Tempo::default(); // 120 bpm 4/4: a bar is 2 s, a beat 0.5 s, 960 ticks a beat
        assert_eq!(TimeFormat::BarsBeats.unit_at_with("2:3.480", 0, r, &t), Some(96_000), "bar");
        assert_eq!(TimeFormat::BarsBeats.unit_at_with("2:3.480", 2, r, &t), Some(24_000), "beat");
        assert_eq!(TimeFormat::BarsBeats.unit_at_with("2:3.480", 5, r, &t), Some(25), "tick: 24,000 / 960");
        let waltz = Tempo::new(60.0, 3, 4).unwrap(); // a bar is 3 s, a beat 1 s
        assert_eq!(TimeFormat::BarsBeats.unit_at_with("3:2.000", 0, r, &waltz), Some(144_000));
        assert_eq!(TimeFormat::BarsBeats.unit_at_with("3:2.000", 2, r, &waltz), Some(48_000));
    }

    #[test]
    fn scrubbing_is_clamped_to_the_file() {
        assert_eq!(TimeFormat::scrub(100, 3, 10, 1000), 130);
        assert_eq!(TimeFormat::scrub(100, -50, 10, 1000), 0);
        assert_eq!(TimeFormat::scrub(990, 5, 10, 1000), 1000);
        assert_eq!(TimeFormat::scrub(5, i64::MIN, usize::MAX, 9), 0);
    }

    #[test]
    fn tick_steps_follow_the_format() {
        assert_eq!(TimeFormat::Decimal.tick_step(0.7, 48_000), 1.0);
        assert!((TimeFormat::Samples.tick_step(0.0011, 48_000) - 100.0 / 48_000.0).abs() < 1e-12);
        assert!((TimeFormat::Smpte30.tick_step(0.02, 48_000) - 1.0 / 30.0).abs() < 1e-12);
        assert!((TimeFormat::Smpte30.tick_step(0.2, 48_000) - 10.0 / 30.0).abs() < 1e-12);
        assert_eq!(TimeFormat::Smpte30.tick_step(3.0, 48_000), 5.0);
        // Bars and Beats at 120 bpm 4/4 (a beat 0.5 s, a bar 2 s): sixty-fourths of a beat, then bars.
        let t = Tempo::default();
        assert!((TimeFormat::BarsBeats.tick_step_with(0.0001, 48_000, &t) - 0.5 / 64.0).abs() < 1e-12);
        assert_eq!(TimeFormat::BarsBeats.tick_step_with(3.0, 48_000, &t), 4.0);
        assert_eq!(TimeFormat::BarsBeats.subdivisions_with(2.0, 48_000, &t), 4, "one bar cuts into its four beats");
        assert_eq!(TimeFormat::Compact.tick_step(5000.0, 48_000), 3600.0);
        assert!((TimeFormat::Smpte24.tick_step(0.02, 48_000) - 1.0 / 24.0).abs() < 1e-12);
        assert!((TimeFormat::Smpte5994.tick_step(0.01, 48_000) - 1001.0 / 60_000.0).abs() < 1e-12);
    }

    #[test]
    fn fine_ticks_cut_the_step_into_whole_units() {
        let r = 48_000;
        assert_eq!(TimeFormat::Decimal.subdivisions(1.0, r), 5);
        assert_eq!(TimeFormat::Decimal.subdivisions(0.002, r), 2);
        assert_eq!(TimeFormat::Decimal.subdivisions(0.5, r), 5);
        assert_eq!(TimeFormat::Decimal.subdivisions(30.0, r), 3);
        assert_eq!(TimeFormat::Decimal.subdivisions(60.0, r), 6);
        assert_eq!(TimeFormat::Samples.subdivisions(1.0 / 48_000.0, r), 1, "one sample cannot be cut");
        assert_eq!(TimeFormat::Samples.subdivisions(100.0 / 48_000.0, r), 5);
        assert_eq!(TimeFormat::Samples.subdivisions(20.0 / 48_000.0, r), 2);
        assert_eq!(TimeFormat::Smpte30.subdivisions(1.0 / 30.0, r), 1, "one frame cannot be cut");
        assert_eq!(TimeFormat::Smpte30.subdivisions(10.0 / 30.0, r), 5);
        assert_eq!(TimeFormat::Smpte30.subdivisions(15.0 / 30.0, r), 3);
        assert_eq!(TimeFormat::Smpte30.subdivisions(5.0, r), 5);
        // Every step the ruler can choose divides evenly in its own format.
        for fmt in TimeFormat::ALL {
            for k in 0..60 {
                let step = fmt.tick_step(f64::from(k) * 0.137 + 1e-4, r);
                assert!(fmt.subdivisions(step, r) >= 1, "{fmt:?} {step}");
            }
        }
    }

    #[test]
    fn times_read_like_a_clock() {
        assert_eq!(format_time(0, 48_000), "0:00.000");
        assert_eq!(format_time(48_000 * 61 + 24_000, 48_000), "1:01.500");
        assert_eq!(format_time(HOUR + 48_000 * 125 + 48, 48_000), "1:02:05.001");
        assert_eq!(format_time(44_099, 44_100), "0:00.999");
        assert_eq!(format_time(5, 0), "0:00.000");
    }
}
