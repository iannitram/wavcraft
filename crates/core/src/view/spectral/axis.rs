/// Where `hz` sits on the spectral display's frequency axis `lo..hi`, 0 at `lo` (the bottom) to 1
/// at `hi` (the top), on the log axis when `log`. Held to 0..=1.
pub fn fraction_of_hz(lo: f32, hi: f32, log: bool, hz: f32) -> f32 {
    let t = if log { (hz / lo).ln() / (hi / lo).ln() } else { (hz - lo) / (hi - lo) };
    if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 }
}

/// The inverse of [`fraction_of_hz`]: the frequency at `t` (0 bottom, 1 top) of the axis.
/// Returns `0.0` if `lo` or `hi` is non-finite or non-positive, and treats non-finite `t` as `0.0`.
pub fn hz_at_fraction(lo: f32, hi: f32, log: bool, t: f32) -> f32 {
    if !lo.is_finite() || !hi.is_finite() || lo <= 0.0 || hi <= 0.0 {
        return 0.0;
    }
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    let hz = if log { lo * (hi / lo).powf(t) } else { lo + (hi - lo) * t };
    if hz.is_finite() { hz } else { 0.0 }
}
