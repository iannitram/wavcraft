//! The second-order filters each mode is made of (RBJ Audio EQ Cookbook).

/// A filter's shape, with its frequency in Hz and its Q.
#[derive(Clone, Copy)]
pub(super) enum Shape {
    HighPass(f64, f64),
    LowPass(f64, f64),
    /// Frequency, Q and gain in dB.
    Peak(f64, f64, f64),
}

#[derive(Clone, Copy)]
pub(super) struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Filter {
    pub(super) fn new(shape: Shape, rate: f64) -> Filter {
        let (hz, q) = match shape {
            Shape::HighPass(hz, q) | Shape::LowPass(hz, q) | Shape::Peak(hz, q, _) => (hz, q),
        };
        let w = 2.0 * std::f64::consts::PI * (hz / rate).clamp(1e-5, 0.49);
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let (b, a0, a2) = match shape {
            Shape::HighPass(..) => ([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], 1.0 + alpha, 1.0 - alpha),
            Shape::LowPass(..) => ([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], 1.0 + alpha, 1.0 - alpha),
            Shape::Peak(_, _, db) => {
                let k = 10f64.powf(db / 40.0);
                ([1.0 + alpha * k, -2.0 * c, 1.0 - alpha * k], 1.0 + alpha / k, 1.0 - alpha / k)
            }
        };
        Filter { b: b.map(|v| v / a0), a: [-2.0 * c / a0, a2 / a0], z: [0.0; 2] }
    }

    pub(super) fn tick(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    pub(super) fn clear(&mut self) {
        self.z = [0.0; 2];
    }
}
