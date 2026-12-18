//! Noise prints (A337 / B066): the average noise magnitude spectrum of a selection, per channel,
//! kept in memory for the session (saving to a file: NoisePrint::save and NoisePrint::load). Noise Reduction
//! ([`crate::effects::NoiseReduction`]) reads the current print.
//!
//! A print stores a *density*: the mean FFT magnitude divided by the root of the window energy,
//! so it does not depend on the FFT size it was captured at. Noise Reduction scales it back to
//! whatever FFT size it runs with.

mod capture;
mod io;
mod session;

pub use capture::capture;
pub use io::{FILE_MAGIC, FILE_VERSION, MAX_FILE_BYTES};
pub use session::{clear, current, set_current};

/// The FFT length a print is captured at.
pub const PRINT_FFT: usize = 4096;

/// The average noise spectrum of a selection.
#[derive(Debug, Clone, PartialEq)]
pub struct NoisePrint {
    pub sample_rate: u32,
    /// Per channel, [`PRINT_FFT`]` / 2 + 1` bins: mean magnitude over the selection's frames
    /// divided by the root of the window energy.
    pub density: Vec<Vec<f32>>,
    /// How many FFT frames were averaged.
    pub frames: usize,
}

impl NoisePrint {
    /// The print for document channel `channel`: a print with fewer channels serves the extra
    /// ones with its last.
    pub fn channel(&self, channel: usize) -> &[f32] {
        &self.density[channel.min(self.density.len().saturating_sub(1))]
    }

    /// The noise magnitude per bin of an `n`-point Hann FFT (`n / 2 + 1` values), by linear
    /// interpolation across frequency.
    pub fn magnitudes(&self, channel: usize, n: usize) -> Vec<f32> {
        let d = self.channel(channel);
        let scale = (0.375 * n as f32).sqrt();
        (0..=n / 2)
            .map(|k| {
                let q = k as f32 * PRINT_FFT as f32 / n as f32;
                let i = (q.floor() as usize).min(d.len() - 1);
                let j = (i + 1).min(d.len() - 1);
                let t = q - i as f32;
                (d[i] * (1.0 - t) + d[j] * t) * scale
            })
            .collect()
    }
}
