use super::axis::FreqAxis;
use super::scale::PARTIAL_KNEE_HZ;

/// One mark on the frequency ruler.
#[derive(Debug, Clone, PartialEq)]
pub struct Tick {
    pub hz: f32,
    /// Position in the band: 0 at the bottom edge, 1 at the top.
    pub t: f32,
    /// "440 Hz", "1.5 kHz".
    pub label: String,
}

impl FreqAxis {
    /// The ruler's marks for a band drawn `extent_px` tall, no two closer than `min_gap_px`.
    /// Linear: multiples of a round step (1, 2 or 5 times a power of ten). Logarithmic: 1, 2, 3,
    /// 5 and so on times a power of ten, as many as fit. Partly logarithmic: the linear marks up
    /// to the knee and the logarithmic ones above it.
    pub fn ticks(&self, extent_px: f32, min_gap_px: f32) -> Vec<Tick> {
        let (lo, hi) = (self.min_hz, self.max_hz);
        if !(hi.is_finite() && lo.is_finite() && hi > lo && extent_px > 0.0 && min_gap_px > 0.0) {
            return Vec::new();
        }
        let hz_values: Vec<f32> = if self.pure_log() {
            let per_decade = f64::from(extent_px) / (f64::from(hi) / f64::from(lo.max(1e-3))).log10().max(1e-6);
            log_marks(lo, hi, per_decade, min_gap_px)
        } else if self.log {
            let knee = PARTIAL_KNEE_HZ;
            let px_per_u = f64::from(extent_px) / (self.u(f64::from(hi)) - self.u(f64::from(lo)));
            let mut marks = linear_marks(lo, hi.min(knee), px_per_u, min_gap_px);
            if hi > knee {
                marks.extend(
                    log_marks(lo.max(knee), hi, px_per_u * f64::from(knee) * std::f64::consts::LN_10, min_gap_px).into_iter().filter(|h| *h > knee),
                );
            }
            // Keep the marks apart across the knee too.
            let mut kept: Vec<f32> = Vec::new();
            for hz in marks {
                let far_enough =
                    kept.last().is_none_or(|prev| (self.fraction_of_hz(hz) - self.fraction_of_hz(*prev)) * extent_px >= min_gap_px * 0.999);
                if far_enough {
                    kept.push(hz);
                }
            }
            kept
        } else {
            let px_per_hz = f64::from(extent_px) / f64::from(hi - lo);
            linear_marks(lo, hi, px_per_hz, min_gap_px)
        };
        hz_values.into_iter().map(|hz| Tick { hz, t: self.fraction_of_hz(hz).clamp(0.0, 1.0), label: format_hz(hz) }).collect()
    }
}

/// Multiples of a round step (1, 2 or 5 times a power of ten) in `lo..=hi`, at least `min_gap_px`
/// apart when a Hz is `px_per_hz` tall.
fn linear_marks(lo: f32, hi: f32, px_per_hz: f64, min_gap_px: f32) -> Vec<f32> {
    let mut out = Vec::new();
    if hi < lo || px_per_hz <= 0.0 || !px_per_hz.is_finite() {
        return out;
    }
    let raw = f64::from(min_gap_px) / px_per_hz;
    let decade = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * decade).find(|s| *s >= raw).unwrap_or(10.0 * decade);
    let mut k = (f64::from(lo) / step).ceil();
    while k * step <= f64::from(hi) * 1.000_001 && out.len() < 512 {
        out.push((k * step) as f32);
        k += 1.0;
    }
    out
}

/// Marks at 1..9 times a power of ten in `lo..=hi`: the first set of mantissas per decade whose
/// closest pair still has `min_gap_px` between them when a decade is `per_decade` pixels tall.
fn log_marks(lo: f32, hi: f32, per_decade: f64, min_gap_px: f32) -> Vec<f32> {
    let sets: [(&[f32], f64); 4] = [
        (&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0], 10f64.log10() - 9f64.log10()),
        (&[1.0, 2.0, 5.0], 2f64.log10()),
        (&[1.0, 3.0], 3f64.log10()),
        (&[1.0], 1.0),
    ];
    let mantissas = sets.iter().find(|(_, closest)| closest * per_decade >= f64::from(min_gap_px)).map_or(&[1.0f32][..], |(m, _)| *m);
    let mut out = Vec::new();
    let first = f64::from(lo.max(1e-3)).log10().floor() as i32;
    let last = f64::from(hi).log10().ceil() as i32;
    for d in first..=last {
        for m in mantissas {
            let hz = m * 10f32.powi(d);
            if hz >= lo * 0.999_999 && hz <= hi * 1.000_001 {
                out.push(hz);
            }
        }
    }
    out
}

/// "440 Hz", "12.5 Hz", "1 kHz", "1.5 kHz", "22.05 kHz".
pub fn format_hz(hz: f32) -> String {
    let trim = |s: String| s.trim_end_matches('0').trim_end_matches('.').to_string();
    if hz.abs() < 1000.0 { format!("{} Hz", trim(format!("{hz:.1}"))) } else { format!("{} kHz", trim(format!("{:.2}", hz / 1000.0))) }
}
