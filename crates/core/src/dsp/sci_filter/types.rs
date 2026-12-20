/// The analogue prototype family used by a scientific filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterFamily {
    Butterworth,
    ChebyshevI,
    ChebyshevII,
    Bessel,
}

/// The supported frequency response shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResponseType {
    Lowpass,
    Highpass,
}

/// One normalised direct-form-II-transposed biquad section.
#[derive(Clone, Copy, Debug)]
pub struct BiquadSection {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    /// Analogue-prototype Q for a second-order section; zero for first order.
    pub q: f64,
}

/// Why a filter could not be designed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SciFilterError {
    /// The Bessel order has no tabulated poles (supported orders are 1 to 8).
    UnsupportedBesselOrder(usize),
}

impl std::fmt::Display for SciFilterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedBesselOrder(order) => write!(f, "Bessel order {order} is not supported; supported Bessel orders are 1 to 8"),
        }
    }
}

impl std::error::Error for SciFilterError {}

#[derive(Clone, Copy)]
pub(super) struct Complex {
    pub(super) re: f64,
    pub(super) im: f64,
}

impl Complex {
    pub(super) fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }
    pub(super) fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }
}

impl Default for Complex {
    fn default() -> Self {
        Self::new(0.0, 0.0)
    }
}
