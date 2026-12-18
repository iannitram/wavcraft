/// The result of [`measure`](super::measure). Levels with nothing to measure (silence, or a range
/// too short for a 400 ms block) are `f64::NEG_INFINITY`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    /// Frames measured.
    pub frames: u64,
    /// Gated integrated loudness, LUFS.
    pub integrated_lufs: f64,
    /// Loudness range, LU (0 when there are fewer than 3 s to measure).
    pub range_lu: f64,
    /// Highest 4x-oversampled peak, dBTP.
    pub true_peak_dbtp: f64,
    /// Highest sample magnitude over every channel, dBFS.
    pub sample_peak_dbfs: f64,
    /// Highest momentary (400 ms) loudness, LUFS.
    pub max_momentary_lufs: f64,
}

impl Loudness {
    /// One line of `key=value` pairs, for the control channel and logs.
    pub fn line(&self) -> String {
        format!(
            "frames={} integrated={} range={:.2} true_peak={} sample_peak={} max_momentary={}",
            self.frames,
            fmt_db(self.integrated_lufs),
            self.range_lu,
            fmt_db(self.true_peak_dbtp),
            fmt_db(self.sample_peak_dbfs),
            fmt_db(self.max_momentary_lufs)
        )
    }
}

fn fmt_db(v: f64) -> String {
    if v.is_finite() { format!("{v:.2}") } else { "-inf".to_string() }
}

/// What the meter reports for "nothing" (soundcraft-dsp's `MIN_DB`) and below, as minus infinity.
pub(super) fn level(v: f32) -> f64 {
    if v.is_finite() && v > -143.0 { f64::from(v) } else { f64::NEG_INFINITY }
}

/// Tech 3342: of the short-term readings, drop those under -70 LUFS, then those more than 20 LU
/// under the mean power of what is left; the range is the 95th minus the 10th percentile (by
/// linear interpolation between neighbours).
pub fn range_of(short_term: &[f32]) -> f64 {
    let power = |l: f32| 10f64.powf((f64::from(l) + 0.691) / 10.0);
    let mean_lufs = |v: &[f32]| -0.691 + 10.0 * (v.iter().map(|l| power(*l)).sum::<f64>() / v.len() as f64).log10();
    let above: Vec<f32> = short_term.iter().copied().filter(|l| *l > -70.0).collect();
    if above.is_empty() {
        return 0.0;
    }
    let gate = mean_lufs(&above) - 20.0;
    let mut kept: Vec<f32> = above.into_iter().filter(|l| f64::from(*l) > gate).collect();
    if kept.is_empty() {
        return 0.0;
    }
    kept.sort_by(f32::total_cmp);
    let at = |p: f64| {
        let x = p * (kept.len() - 1) as f64;
        let (i, frac) = (x.floor() as usize, x.fract());
        let a = f64::from(kept[i]);
        let b = f64::from(kept[(i + 1).min(kept.len() - 1)]);
        a + (b - a) * frac
    };
    at(0.95) - at(0.10)
}
