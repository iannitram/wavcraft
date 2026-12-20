//! Frequency Band Splitter, part a (roadmap A166). The splitter copies a selection into up to
//! eight band tracks, each holding one slice of the spectrum, cut at crossover frequencies. This
//! file plans those slices: where the crossovers go (evenly spaced on a logarithmic frequency
//! axis, so each band covers the same number of octaves), which frequency range each band covers,
//! and which band a frequency falls in. No filtering and no tracks are made here.
//!
//! Frequencies are in Hz. Every calculation runs in f64 and is cast to f32 once, at the end.

/// The fewest bands a split can have.
pub const MIN_BANDS: usize = 2;

/// The most bands a split can have.
pub const MAX_BANDS: usize = 8;

/// One band of a split: it covers `low_hz` up to, but not including, `high_hz`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub low_hz: f32,
    pub high_hz: f32,
}

impl Band {
    /// Whether `hz` is in this band: at or above `low_hz` and below `high_hz`.
    pub fn contains(&self, hz: f32) -> bool {
        hz >= self.low_hz && hz < self.high_hz
    }
}

/// The `bands - 1` crossover frequencies of a split into `bands` bands, evenly spaced on a
/// logarithmic axis between `low_hz` and `high_hz`: crossover `k` (1 up to `bands - 1`) is
/// `low_hz * (high_hz / low_hz)^(k / bands)`. The result is in rising order.
///
/// Errors: `bands` outside `MIN_BANDS..=MAX_BANDS` gives `a band split needs 2 to 8 bands`; a
/// `low_hz` or `high_hz` that is not finite, a `low_hz` that is not above 0, or a `high_hz` that
/// is not above `low_hz` gives `the crossover range must be finite, above 0 Hz, with low below high`.
/// The bands check comes first.
pub fn crossover_points(bands: usize, low_hz: f32, high_hz: f32) -> Result<Vec<f32>, String> {
    if !(MIN_BANDS..=MAX_BANDS).contains(&bands) {
        return Err("a band split needs 2 to 8 bands".to_string());
    }
    if !low_hz.is_finite() || !high_hz.is_finite() || low_hz <= 0.0 || high_hz <= low_hz {
        return Err("the crossover range must be finite, above 0 Hz, with low below high".to_string());
    }
    let low = f64::from(low_hz);
    let ratio = f64::from(high_hz) / low;
    Ok((1..bands).map(|k| (low * ratio.powf(k as f64 / bands as f64)) as f32).collect())
}

/// The bands of a split at `sample_rate`: the first starts at 0 Hz, each next band starts where
/// the one before ends (at a crossover from `crossover_points`), and the last ends at half the
/// sample rate. There are `bands` of them.
///
/// Errors are those of `crossover_points`, then `the sample rate must be above 0` for a
/// `sample_rate` of 0, then `the crossover range must end below half the sample rate` when
/// `high_hz` is not below half the sample rate.
pub fn band_plan(bands: usize, low_hz: f32, high_hz: f32, sample_rate: u32) -> Result<Vec<Band>, String> {
    let points = crossover_points(bands, low_hz, high_hz)?;
    if sample_rate == 0 {
        return Err("the sample rate must be above 0".to_string());
    }
    let nyquist = sample_rate as f32 / 2.0;
    if high_hz >= nyquist {
        return Err("the crossover range must end below half the sample rate".to_string());
    }
    let mut edges = Vec::with_capacity(bands + 1);
    edges.push(0.0);
    edges.extend(points);
    edges.push(nyquist);
    Ok(edges.windows(2).map(|w| Band { low_hz: w[0], high_hz: w[1] }).collect())
}

/// The index of the band of `plan` that holds `hz`, or `None`. The last band also holds its own
/// upper edge, so half the sample rate is in the last band. NaN and frequencies outside the plan
/// give `None`.
pub fn band_index(plan: &[Band], hz: f32) -> Option<usize> {
    if let Some(i) = plan.iter().position(|b| b.contains(hz)) {
        return Some(i);
    }
    match plan.last() {
        Some(band) if band.high_hz == hz => Some(plan.len() - 1),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
