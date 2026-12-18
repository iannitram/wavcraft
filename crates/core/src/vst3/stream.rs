use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use soundcraft_dsp::Plugin;
use soundcraft_vst3_host as host;

use crate::effects::EffectStream;
use crate::rack::MAX_BLOCK;

use super::flush::{FLUSH_POLL, Hosted, Link, flush_loop};
use super::registry::resolve;

/// A loaded plugin as a rack stream: planar blocks in, planar blocks out.
pub(super) struct Vst3Stream {
    pub(super) link: Arc<Link>,
    io: Vec<Vec<f32>>,
}

impl Vst3Stream {
    pub(super) fn new(plugin: Box<dyn Hosted>, name: String, channels: usize, poll: Duration) -> Result<Vst3Stream, String> {
        let link = Arc::new(Link {
            plugin: Mutex::new(plugin),
            flush: AtomicBool::new(false),
            broken: AtomicBool::new(false),
            dirty: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
        let worker = Arc::clone(&link);
        std::thread::Builder::new()
            .name("wavcraft-vst3-flush".into())
            .spawn(move || flush_loop(&worker, &name, poll))
            .map_err(|e| format!("cannot start the plugin flush thread: {e}"))?;
        let io = (0..channels).map(|_| Vec::with_capacity(MAX_BLOCK)).collect();
        Ok(Vst3Stream { link, io })
    }
}

impl Drop for Vst3Stream {
    fn drop(&mut self) {
        self.link.stop.store(true, Ordering::Release);
    }
}

/// The plugin is out of the signal path (flushing, failed, or busy): the input goes through.
fn bypass(input: &[&[f32]], output: &mut [&mut [f32]]) {
    for (i, dst) in output.iter_mut().enumerate() {
        let k = input.get(i).map_or(0, |src| src.len().min(dst.len()));
        if let Some(src) = input.get(i) {
            dst[..k].copy_from_slice(&src[..k]);
        }
        dst[k..].fill(0.0);
    }
}

impl EffectStream for Vst3Stream {
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let n = input.first().map_or(0, |c| c.len()).min(MAX_BLOCK);
        let link = &*self.link;
        // `try_lock` never waits: while the flush thread holds the plugin, the block bypasses it.
        let guard = if link.flush.load(Ordering::Acquire) || link.broken.load(Ordering::Acquire) { None } else { link.plugin.try_lock().ok() };
        let Some(mut plugin) = guard else {
            bypass(input, output);
            return;
        };
        for (buf, src) in self.io.iter_mut().zip(input) {
            buf.clear();
            buf.extend_from_slice(&src[..n]);
        }
        link.dirty.store(true, Ordering::Relaxed);
        plugin.process(&mut self.io, n);
        for (dst, buf) in output.iter_mut().zip(&self.io) {
            let k = buf.len().min(dst.len());
            dst[..k].copy_from_slice(&buf[..k]);
            dst[k..].fill(0.0);
        }
    }

    /// Ask for a full flush of the plugin (#931). Audio-thread safe: it sets a flag and clears the
    /// stream's own buffers. The flush itself, `Vst3Plugin::reactivate`, allocates and may lock, so
    /// it runs on the stream's flush thread; until it finishes the plugin is bypassed.
    fn reset(&mut self) {
        // Nothing processed since the last flush (a freshly built rack, or a second restart in a
        // row): the plugin holds no tail, so it keeps playing with no bypass. A failed earlier
        // flush still needs its retry.
        if self.link.dirty.swap(false, Ordering::AcqRel) || self.link.broken.load(Ordering::Acquire) {
            self.link.flush.store(true, Ordering::Release);
        }
        for buf in &mut self.io {
            buf.clear();
        }
    }
}

/// Load the plugin `spec` names into a stream for `channels` channels at `rate` Hz. All memory is
/// allocated here (blocks of up to [`MAX_BLOCK`] frames).
pub fn open_stream(spec: &str, channels: usize, rate: u32) -> Result<Box<dyn EffectStream>, String> {
    let f = resolve(spec)?;
    // Registers just this bundle with the host, so it never scans the default folders itself.
    host::add_search_dir(Path::new(&f.path));
    let mut plugin = host::instantiate_plugin(&f.id).map_err(|e| format!("cannot load {}: {e}", f.name))?;
    plugin.prepare(rate as f32, MAX_BLOCK, channels);
    Ok(Box::new(Vst3Stream::new(Box::new(plugin), f.name, channels, FLUSH_POLL)?))
}
