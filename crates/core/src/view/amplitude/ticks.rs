use super::scale::linear_text;
use super::{AmpScale, AmpZoom};

/// One mark on the amplitude ruler: a level from 0 up to full scale 1, and its text (for the
/// negative side the text of a linear scale gets a minus sign: [`AmpScale::label`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Tick {
    pub amp: f32,
    pub label: String,
}

impl AmpScale {
    /// The marks for a lane whose half height is `half_px` pixels at vertical zoom `zoom`, at
    /// least `min_gap_px` apart, from the centre up to the top edge (only levels in view).
    pub fn ticks(self, zoom: AmpZoom, half_px: f32, min_gap_px: f32) -> Vec<Tick> {
        let visible = 1.0 / f64::from(zoom.get());
        let px_per_amp = f64::from(half_px.max(1.0)) * f64::from(zoom.get());
        let gap = f64::from(min_gap_px.max(1.0));
        let mut out = Vec::new();
        match self {
            AmpScale::Db => {
                // Full scale down, skipping marks that would crowd the one before.
                let mut last = f64::NEG_INFINITY;
                for db in [0, -1, -2, -3, -4, -6, -9, -12, -15, -18, -24, -30, -36, -42, -48, -60, -72, -84, -96, -120, -144] {
                    let amp = 10f64.powf(f64::from(db) / 20.0);
                    if amp > visible * 1.0001 {
                        continue;
                    }
                    let y = amp * px_per_amp;
                    if last - y >= gap || last == f64::NEG_INFINITY {
                        out.push(Tick { amp: amp as f32, label: format!("{db}") });
                        last = y;
                    }
                }
            }
            _ => {
                let full = self.full_scale();
                let step = nice_step(gap * full / px_per_amp);
                let top = visible * full;
                let mut k = 0u32;
                while f64::from(k) * step <= top * 1.0001 && k < 200 {
                    let value = f64::from(k) * step;
                    let amp = (value / full) as f32;
                    out.push(Tick { amp, label: linear_text(value) });
                    k += 1;
                }
            }
        }
        out
    }
}

/// The smallest 1, 2, 2.5 or 5 times a power of ten that is at least `min`.
fn nice_step(min: f64) -> f64 {
    if !min.is_finite() || min <= 0.0 {
        return 1.0;
    }
    let mag = 10f64.powf(min.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= min * 0.9999).unwrap_or(10.0 * mag)
}
