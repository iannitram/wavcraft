//! Plosives: short bursts of low-frequency energy (below [`Config::plosive_band_hz`]) that stand
//! well above both the rest of the spectrum and the low band's own level nearby.

use std::f64::consts::{PI, SQRT_2};

use super::{Config, Finding, Kind, Severity, Sink, Ticker, db};
use crate::spectrogram::Samples;

/// Frames either side of a frame whose median low-band level it is compared with (0.5 s).
const NEIGHBOURS: usize = 50;
/// A finding grows over adjacent frames whose low band is at least this share of the run's loudest
/// low-band frame, so it covers a decaying burst's tail but not steady hum under it (K4.4a). 10 %
/// (-20 dB), not 25 %: `every_fault()`'s burst is still 13.5 % of its peak in its 60 to 70 ms frame
/// (25 % would cut it at 50 ms), and the hum in `a_burst_over_hum_does_not_grow_over_the_hum` is
/// 4 to 7.2 % of that burst's peak.
const GROWTH_SHARE: f64 = 0.1;
/// A grown frame must also be low-dominant: its low band at least this many times that same frame's
/// band above, so a voice straight after a burst stops the growth (K4.4a; the owner's ruling of
/// 2026-11-17).
const GROWTH_DOMINANCE: f64 = 2.0;
/// Low-band RMS under this (linear, about -45 dBFS) is not a plosive however it compares.
const FLOOR: f64 = 0.005_6;

/// A 2nd-order Butterworth low-pass or high-pass (direct form I), run twice for 24 dB per octave.
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    /// Per stage: the last two inputs, then the last two outputs.
    state: [[f64; 4]; 2],
}

impl Filter {
    fn new(rate: f64, hz: f64, high: bool) -> Filter {
        let w = (PI * hz / rate).tan();
        let k = 1.0 + SQRT_2 * w + w * w;
        let b = if high { [1.0 / k, -2.0 / k, 1.0 / k] } else { [w * w / k, 2.0 * w * w / k, w * w / k] };
        Filter { b, a: [2.0 * (w * w - 1.0) / k, (1.0 - SQRT_2 * w + w * w) / k], state: [[0.0; 4]; 2] }
    }

    fn run(&mut self, x: f64) -> f64 {
        let (b, a) = (self.b, self.a);
        self.state.iter_mut().fold(x, |x, s| {
            let y = b[0] * x + b[1] * s[0] + b[2] * s[1] - a[0] * s[2] - a[1] * s[3];
            *s = [x, s[0], y, s[2]];
            y
        })
    }
}

/// Whether a frame next to a plosive run whose loudest low-band frame is `peak` belongs to the same
/// burst: not clipped, its low band at least [`GROWTH_SHARE`] of `peak`, and at least
/// [`GROWTH_DOMINANCE`] times its own band above.
fn grows((lo, rest, clipped): (f64, f64, bool), peak: f64) -> bool {
    !clipped && lo >= GROWTH_SHARE * peak && lo >= GROWTH_DOMINANCE * rest
}

/// `None` when the scan was cancelled.
pub(super) fn plosive_pass(src: &dyn Samples, channel: usize, cfg: &Config, sink: &mut Sink, tick: &mut Ticker) -> Option<()> {
    let len = src.len();
    let frame = (cfg.ms(cfg.plosive_frame_ms) as usize).max(1);
    // The rest of the spectrum starts an octave above the band, so a voice's fundamental, which sits
    // at its edge, does not count as plosive energy.
    let rate = f64::from(cfg.sample_rate);
    let (mut low, mut high) = (Filter::new(rate, cfg.plosive_band_hz, false), Filter::new(rate, cfg.plosive_band_hz * 2.0, true));
    // Per whole frame: low-band RMS, RMS above the band, and whether a sample clipped.
    let mut frames: Vec<(f64, f64, bool)> = Vec::with_capacity(len / frame);
    let mut buf = vec![0f32; frame * 100];
    let mut pos = 0usize;
    while len - pos >= frame {
        let n = (len - pos).min(buf.len());
        src.read(pos, &mut buf[..n]);
        for f in buf[..n].chunks_exact(frame) {
            let (mut lo, mut hi, mut clipped) = (0.0, 0.0, false);
            for &x in f {
                lo += low.run(f64::from(x)).powi(2);
                hi += high.run(f64::from(x)).powi(2);
                clipped |= x.abs() >= cfg.clip_level;
            }
            let n = frame as f64;
            frames.push(((lo / n).sqrt(), (hi / n).sqrt(), clipped));
        }
        pos += n - n % frame;
        tick.step((n - n % frame) as u64)?;
    }

    let ratio = f64::from(cfg.plosive_ratio);
    let burst: Vec<bool> = (0..frames.len())
        .map(|i| {
            let (lo, rest, clipped) = frames[i];
            if clipped || lo < FLOOR || lo < ratio * rest {
                return false;
            }
            let mut near: Vec<f64> = frames[i.saturating_sub(NEIGHBOURS)..(i + NEIGHBOURS + 1).min(frames.len())].iter().map(|f| f.0).collect();
            let mid = near.len() / 2;
            near.select_nth_unstable_by(mid, f64::total_cmp);
            lo >= ratio * near[mid]
        })
        .collect();

    let min_frames = (cfg.ms(cfg.plosive_min_ms) as usize).div_ceil(frame).max(1);
    // The end of the last finding: a later run's growth stops there, so findings never overlap.
    let mut done = 0;
    let mut i = 0;
    while i < burst.len() {
        if !burst[i] {
            i += 1;
            continue;
        }
        let j = (i..burst.len()).find(|&j| !burst[j]).unwrap_or(burst.len());
        if j - i >= min_frames {
            let peak = frames[i..j].iter().map(|f| f.0).fold(0.0, f64::max);
            let mut start = i;
            while start > done && grows(frames[start - 1], peak) {
                start -= 1;
            }
            let mut end = j;
            while end < frames.len() && grows(frames[end], peak) {
                end += 1;
            }
            let top = frames[start..end].iter().map(|f| f.0).fold(0.0, f64::max);
            sink.push(Finding {
                kind: Kind::Plosive,
                severity: Severity::Warning,
                channel: Some(channel),
                start: (start * frame) as u64,
                end: (end * frame) as u64,
                value: db(top),
                sample_peak: 0.0,
            });
            (i, done) = (end, end);
        } else {
            i = j;
        }
    }
    Some(())
}
