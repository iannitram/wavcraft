use std::io;
use std::ops::Range;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use wavcraft_core::DocState;
use wavcraft_core::doc::edit::ChannelMask;
use wavcraft_core::effects::Effect;
use wavcraft_core::record::MonitorRing;

use super::worker::{self, Msg, Output};

/// The ring's size in frames. Small on purpose: the delay it can add stays short.
const RING_FRAMES: usize = 4096;

/// A running preview. Dropping it stops the worker and waits for it to end.
pub struct EffectPreview {
    tx: Sender<Msg>,
    ring: Arc<MonitorRing>,
    #[cfg(test)]
    error: Arc<Mutex<Option<String>>>,
    out_rate: u32,
    handle: Option<JoinHandle<()>>,
}

impl EffectPreview {
    /// Start a worker that loops `range` (the whole file when empty) through `effect` with
    /// `params`, on its own copy of `doc`. A spawn failure is returned; a bad selection or
    /// settings are reported through [`EffectPreview::error`] once the worker has run.
    #[cfg(test)]
    pub fn start(
        doc: DocState,
        effect: &'static dyn Effect,
        params: Vec<f64>,
        range: Range<u64>,
        channels: ChannelMask,
    ) -> io::Result<EffectPreview> {
        let rate = doc.sample_rate();
        EffectPreview::start_at_rate(doc, effect, params, range, channels, rate)
    }

    /// Like `EffectPreview::start`, but the ring holds frames at `out_rate` (the output
    /// device's rate): the blocks are resampled when it differs from the file's rate. An
    /// `out_rate` of 0 means the file rate.
    pub fn start_at_rate(
        doc: DocState,
        effect: &'static dyn Effect,
        params: Vec<f64>,
        range: Range<u64>,
        channels: ChannelMask,
        out_rate: u32,
    ) -> io::Result<EffectPreview> {
        let out_rate = if out_rate == 0 { doc.sample_rate() } else { out_rate };
        let doc_channels = doc.channel_count();
        let ring = MonitorRing::new(RING_FRAMES, u16::try_from(doc_channels).unwrap_or(u16::MAX));
        let (tx, rx) = mpsc::channel();
        let error = Arc::new(Mutex::new(None));
        #[cfg(test)]
        let error_slot = Arc::clone(&error);
        let output = Output { ring: Arc::clone(&ring), rx, error, out_rate };
        let handle = thread::Builder::new().name("effect-preview".into()).spawn(move || worker::run(doc, effect, params, range, channels, output))?;
        Ok(EffectPreview {
            tx,
            ring,
            #[cfg(test)]
            error: error_slot,
            out_rate,
            handle: Some(handle),
        })
    }

    /// The ring the worker fills, for the output to read.
    pub fn ring(&self) -> Arc<MonitorRing> {
        Arc::clone(&self.ring)
    }

    /// The rate of the frames in the ring, for `Player::set_monitor`.
    pub fn out_rate(&self) -> u32 {
        self.out_rate
    }

    /// Send new settings. They take effect at the current position; a dead worker is reported
    /// through `EffectPreview::error`.
    pub fn set_params(&self, params: Vec<f64>) {
        let _ = self.tx.send(Msg::Params(params));
    }

    /// Play the selection dry (`true`) or through the effect, as the dialog's Power button says.
    pub fn set_bypass(&self, bypass: bool) {
        let _ = self.tx.send(Msg::Bypass(bypass));
    }

    /// The first failure the worker reported, if any.
    #[cfg(test)]
    pub fn error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|slot| slot.clone())
    }

    /// Whether the worker thread is still running.
    #[cfg(test)]
    pub fn is_running(&self) -> bool {
        self.handle.as_ref().is_some_and(|h| !h.is_finished())
    }

    /// Stop the worker and wait for it to end; the same as dropping the preview.
    pub fn stop(self) {
        drop(self);
    }
}

impl Drop for EffectPreview {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
