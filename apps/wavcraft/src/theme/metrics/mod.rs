//! Named UI layout metrics, default values, and Large-controls state (M3, M4).

mod defaults;
mod state;
mod types;

pub use defaults::DEFAULT_METRICS;
pub use state::{metrics, metrics_for, set_large};
pub use types::Metrics;
