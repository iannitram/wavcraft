//! Dynamics Processing effect with piecewise/spline transfer curves and sidechain band limiting.

mod curve;
mod params;
mod processor;
#[cfg(test)]
mod tests;

pub use curve::Curve;
pub use params::dynproc;
pub use processor::DynamicsProcessing;
