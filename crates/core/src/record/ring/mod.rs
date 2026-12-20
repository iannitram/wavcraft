//! Lock-free single-producer, single-consumer audio ring buffers for recording and monitoring.

mod monitor;
mod take;

#[cfg(test)]
mod tests;

pub use monitor::MonitorRing;
pub use take::Ring;
