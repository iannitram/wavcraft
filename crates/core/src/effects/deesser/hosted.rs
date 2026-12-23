//! Wrapper for running a `soundcraft-dsp` plugin over channel slices.

use soundcraft_dsp::Plugin;

/// The longest block the plugin is prepared for: an offline run's chunk, and far above a live
/// rack block.
const BLOCK: usize = 65_536;

/// A SoundCraft plugin over slices (it wants one `Vec<f32>` per channel).
pub(super) struct Hosted {
    plugin: Box<dyn Plugin>,
    bufs: Vec<Vec<f32>>,
}

impl Hosted {
    /// Instantiate and configure a `soundcraft-dsp` plugin with pre-sized channel scratch buffers.
    pub(super) fn new(id: &str, rate: u32, channels: usize, settings: &[(&str, f64)]) -> Option<Hosted> {
        let mut plugin = soundcraft_dsp::create(id)?;
        plugin.prepare(rate as f32, BLOCK, channels);
        for (k, v) in settings {
            plugin.set_param(k, *v as f32);
        }
        // Reserved here, so `run` does not allocate on the audio thread. One by one: `vec![_; n]`
        // clones, and a clone of an empty vector has no capacity.
        let bufs = (0..channels).map(|_| Vec::with_capacity(BLOCK)).collect();
        Some(Hosted { plugin, bufs })
    }

    /// Copy channel slices into the plugin's owned buffers, run it in place, and copy results back.
    pub(super) fn run(&mut self, io: &mut [&mut [f32]]) {
        let n = io.first().map_or(0, |b| b.len());
        for (b, src) in self.bufs.iter_mut().zip(io.iter()) {
            b.clear();
            b.extend_from_slice(src);
        }
        self.plugin.process(&mut self.bufs, n);
        for (dst, b) in io.iter_mut().zip(&self.bufs) {
            dst.copy_from_slice(&b[..n]);
        }
    }

    /// Clear plugin state and empty the scratch buffers.
    pub(super) fn reset(&mut self) {
        self.plugin.reset();
        // The next run clears these anyway; clearing now leaves no old samples behind.
        for b in &mut self.bufs {
            b.clear();
        }
    }
}
