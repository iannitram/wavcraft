//! Complex arithmetic, analog prototype pole solvers (Bessel, Butterworth, Chebyshev), and
//! transition-bandwidth order estimation for the Scientific Filter.

use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct C {
    pub(super) re: f64,
    pub(super) im: f64,
}

impl C {
    /// Construct a complex number `re + i * im` for pole-zero filter design.
    pub(super) const fn new(re: f64, im: f64) -> C {
        C { re, im }
    }
    /// Return the complex sum `self + o`.
    pub(super) fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    /// Return the complex difference `self - o`.
    pub(super) fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
    /// Return the complex product `self * o`.
    pub(super) fn mul(self, o: C) -> C {
        C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    /// Return the complex quotient `self / o`, returning `0` if `o` has zero norm.
    pub(super) fn div(self, o: C) -> C {
        let d = o.re * o.re + o.im * o.im;
        if d == 0.0 {
            return C::new(0.0, 0.0);
        }
        C::new((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
    /// Scale both real and imaginary parts by the real factor `k`.
    pub(super) fn scale(self, k: f64) -> C {
        C::new(self.re * k, self.im * k)
    }
    /// Return the Euclidean modulus `|self|`.
    pub(super) fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    /// Return the principal complex square root with non-negative real part.
    pub(super) fn sqrt(self) -> C {
        let r = self.abs();
        // Half-angle formula avoids polar atan2/sin/cos and preserves sign of im.
        let re = ((r + self.re) / 2.0).max(0.0).sqrt();
        let im = ((r - self.re) / 2.0).max(0.0).sqrt();
        C::new(re, if self.im < 0.0 { -im } else { im })
    }
}

/// Roots of the reverse Bessel polynomial of order `n`, by Durand-Kerner.
pub(super) fn bessel_poles(n: usize) -> Vec<C> {
    // a_k = (2n - k)! / (2^(n-k) k! (n-k)!); a_n = 1 and a_k / a_(k+1) = (2n - k)(k + 1) / (2 (n - k)).
    let mut a = vec![0.0f64; n + 1];
    a[n] = 1.0;
    for k in (0..n).rev() {
        a[k] = a[k + 1] * ((2 * n - k) * (k + 1)) as f64 / (2 * (n - k)) as f64;
    }
    let eval = |z: C| {
        let mut acc = C::new(a[n], 0.0);
        for k in (0..n).rev() {
            acc = acc.mul(z).add(C::new(a[k], 0.0));
        }
        acc
    };
    let scale = a[0].powf(1.0 / n as f64);
    let mut roots: Vec<C> = (0..n).map(|k| C::new(0.4, 0.9).scale(scale).mul(C::new((k as f64).cos(), (k as f64).sin()))).collect();
    for _ in 0..500 {
        let mut moved = 0.0f64;
        for i in 0..n {
            let mut den = C::new(1.0, 0.0);
            for j in 0..n {
                if i != j {
                    den = den.mul(roots[i].sub(roots[j]));
                }
            }
            let step = eval(roots[i]).div(den);
            roots[i] = roots[i].sub(step);
            moved = moved.max(step.abs());
        }
        if moved < 1e-12 * scale {
            break;
        }
    }
    // Scale so that |H(j)| = 1/sqrt(2), H(s) = a0 / poly(s).
    let mag = |w: f64| a[0] / eval(C::new(0.0, w)).abs();
    let (mut lo, mut hi) = (1e-3f64, 1e3f64);
    for _ in 0..200 {
        let mid = (lo * hi).sqrt();
        if mag(mid) > std::f64::consts::FRAC_1_SQRT_2 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let w3 = (lo * hi).sqrt();
    roots.into_iter().map(|r| r.scale(1.0 / w3)).collect()
}

/// Compute left-half-plane analog Butterworth prototype poles of order `n` on the unit circle.
pub(super) fn butter_poles(n: usize) -> Vec<C> {
    (0..n)
        .map(|k| {
            let t = PI * (2 * k + n + 1) as f64 / (2 * n) as f64;
            C::new(t.cos(), t.sin())
        })
        .collect()
}

/// Compute left-half-plane Chebyshev Type I prototype poles of order `n` with `ripple_db` passband ripple.
pub(super) fn cheby_poles(n: usize, ripple_db: f64) -> Vec<C> {
    // Ripple factor epsilon and hyperbolic eccentricity mu place poles on an ellipse in the left half-plane.
    let eps = (10f64.powf(ripple_db.max(0.01) / 10.0) - 1.0).sqrt();
    let mu = (1.0 / eps).asinh() / n as f64;
    (0..n)
        .map(|k| {
            let t = PI * (2 * k + 1) as f64 / (2 * n) as f64;
            C::new(-mu.sinh() * t.sin(), mu.cosh() * t.cos())
        })
        .collect()
}

/// The prototype order for a transition: `ratio` is the stop edge over the pass edge in the
/// prototype's frequency (above 1).
pub(super) fn order_for(kind: usize, ratio: f64, stop_db: f64, ripple_db: f64) -> usize {
    let ratio = ratio.max(1.0001);
    let ap = ripple_db.max(0.01);
    let d = ((10f64.powf(stop_db / 10.0) - 1.0) / (10f64.powf(ap / 10.0) - 1.0)).max(1.0001);
    let n = match kind {
        2 | 3 => d.sqrt().acosh() / ratio.acosh(),
        _ => d.log10() / (2.0 * ratio.log10()),
    };
    (n.ceil() as usize).max(1)
}
