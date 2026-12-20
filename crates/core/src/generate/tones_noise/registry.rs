use crate::effects::ParamDesc;

use super::noise::Noise;
use super::tones::Tones;

/// A signal made one chunk at a time, in order.
pub trait Source: Send {
    /// Fill `out` with the next `out.len()` samples.
    fn fill(&mut self, out: &mut [f32]);
}

/// A named signal generator with settings.
pub trait Generator: Sync {
    /// Stable lowercase key (`tone`), the name `GENERATE` takes.
    fn id(&self) -> &'static str;
    /// Menu text and the undo step's name.
    fn name(&self) -> &'static str;
    /// The settings, which include a `dur` (seconds).
    fn parameters(&self) -> &'static [ParamDesc];
    /// The source for one channel. `seed` makes noise repeatable; each channel mixes in its
    /// own index so channels differ.
    fn source(&self, params: &[f64], sample_rate: u32, channel: usize, seed: u64) -> Box<dyn Source>;
    /// The length in seconds (the `dur` setting).
    fn duration(&self, params: &[f64]) -> f64 {
        self.parameters().iter().position(|p| p.id == "dur").and_then(|i| params.get(i)).copied().unwrap_or(0.0)
    }
}

/// Every generator, in Generate-menu order.
pub static REGISTRY: &[&dyn Generator] = &[&Tones, &Noise];

pub fn all() -> &'static [&'static dyn Generator] {
    REGISTRY
}

/// The generator with this [`Generator::id`].
pub fn find(id: &str) -> Option<&'static dyn Generator> {
    REGISTRY.iter().copied().find(|g| g.id() == id)
}

/// Default settings for `g`.
pub fn defaults(g: &dyn Generator) -> Vec<f64> {
    g.parameters().iter().map(|p| p.default).collect()
}

/// Check `params` for `g` (count and ranges).
pub fn validate(g: &dyn Generator, params: &[f64]) -> Result<(), String> {
    crate::effects::validate_list(g.name(), g.parameters(), params)
}

/// Settings from `key=value` text over the defaults (see [`crate::effects::parse_params`]).
pub fn parse_params(g: &dyn Generator, args: &str) -> Result<Vec<f64>, String> {
    crate::effects::parse_list(g.name(), g.parameters(), args)
}

/// `n` frames per channel of `g`, in memory: only for short previews.
pub fn render(g: &dyn Generator, params: &[f64], sample_rate: u32, channels: usize, frames: usize, seed: u64) -> Vec<Vec<f32>> {
    (0..channels)
        .map(|c| {
            let mut out = vec![0.0f32; frames];
            g.source(params, sample_rate, c, seed).fill(&mut out);
            out
        })
        .collect()
}

/// `10^(db/20)`.
pub(super) fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}
