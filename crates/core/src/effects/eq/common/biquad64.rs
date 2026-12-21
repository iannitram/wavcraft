//! Double-precision transposed direct form II biquad for Ultra-Quiet EQ mode.

use soundcraft_dsp::biquad::Coeffs;

/// Double-precision transposed direct form II biquad for Ultra-Quiet mode.
#[derive(Clone, Copy)]
pub(super) struct Biquad64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad64 {
    /// Promote single-precision RBJ biquad coefficients to a zero-initialized `f64` section.
    pub(super) fn from_coeffs(c: Coeffs) -> Self {
        Self { b0: f64::from(c.b0), b1: f64::from(c.b1), b2: f64::from(c.b2), a1: f64::from(c.a1), a2: f64::from(c.a2), z1: 0.0, z2: 0.0 }
    }

    /// Zero the transposed Direct Form II delay registers `z1` and `z2`.
    pub(super) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Filter `samples` in place using `f64` transposed Direct Form II arithmetic, resetting on non-finite output.
    pub(super) fn process_block(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            let x = f64::from(*s);
            // Transposed Direct Form II in f64 lowers quantization noise floor for Ultra-Quiet mode.
            let y = self.b0 * x + self.z1;
            self.z1 = self.b1 * x - self.a1 * y + self.z2;
            self.z2 = self.b2 * x - self.a2 * y;
            if y.is_finite() {
                *s = y as f32;
            } else {
                self.reset();
                *s = 0.0;
            }
        }
    }
}
