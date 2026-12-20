use crate::effects::{self, EffectStream};

use super::RackConfig;

/// The most channels a rack processes (more are passed through).
pub const MAX_CHANNELS: usize = 8;
/// Frames the processor handles at a time (its buffers are this long).
pub const MAX_BLOCK: usize = 1024;

fn gain(db: f64) -> f32 {
    10f64.powf(db / 20.0) as f32
}

/// A rack ready to run: its effect streams, gains and buffers, all allocated. Not `Clone`; build
/// another from the same [`RackConfig`] when the settings change.
pub struct RackProcessor {
    channels: usize,
    rate: u32,
    pub(super) streams: Vec<Box<dyn EffectStream>>,
    input_gain: f32,
    output_gain: f32,
    mix: f32,
    /// The signal as it came in (for Mix).
    dry: Vec<Vec<f32>>,
    a: Vec<Vec<f32>>,
    b: Vec<Vec<f32>>,
}

impl RackProcessor {
    /// Build for `channels` channels (at most [`MAX_CHANNELS`]) at `rate` Hz. Slots that are off
    /// or empty are left out; a rack with master power off has no effects and unity gains.
    pub fn new(config: &RackConfig, channels: usize, rate: u32) -> Result<RackProcessor, String> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(format!("the rack handles 1 to {MAX_CHANNELS} channels, not {channels}"));
        }
        let mut streams = Vec::new();
        if config.power {
            for s in config.active_slots() {
                if let Some(spec) = s.effect.as_deref().filter(|e| crate::vst3::is_vst3(e)) {
                    streams.push(crate::vst3::open_stream(spec, channels, rate)?);
                    continue;
                }
                let Some(e) = s.effect.as_deref().and_then(effects::find) else { continue };
                streams.push(effects::open_stream(e, &s.params, channels, rate)?);
            }
        }
        let (input_db, output_db, mix) = if config.power { (config.input_db, config.output_db, config.mix_pct) } else { (0.0, 0.0, 100.0) };
        let buf = || vec![vec![0.0f32; MAX_BLOCK]; channels];
        Ok(RackProcessor {
            channels,
            rate,
            streams,
            input_gain: gain(input_db),
            output_gain: gain(output_db),
            mix: (mix / 100.0) as f32,
            dry: buf(),
            a: buf(),
            b: buf(),
        })
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Clear every effect's state (delay lines, reverb buffers, filter memory, envelopes) and the
    /// rack's own buffers, as a newly built processor has it. Allocation-free: safe on the audio
    /// thread, so a seek or restart can start from a clean position with no tail from the old one.
    pub fn reset(&mut self) {
        for stream in &mut self.streams {
            stream.reset();
        }
        for buf in self.dry.iter_mut().chain(self.a.iter_mut()).chain(self.b.iter_mut()) {
            buf.fill(0.0);
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The input buffer of channel `ch` for [`run_chunk`](Self::run_chunk): fill its first `n`
    /// frames (`n` up to [`MAX_BLOCK`]).
    pub fn chunk_in(&mut self, ch: usize) -> &mut [f32] {
        &mut self.dry[ch]
    }

    /// The processed first `n` frames of channel `ch`, after [`run_chunk`](Self::run_chunk).
    pub fn chunk_out(&self, ch: usize) -> &[f32] {
        &self.a[ch]
    }

    /// Process the first `n` frames filled with [`chunk_in`](Self::chunk_in). No allocation.
    pub fn run_chunk(&mut self, n: usize) {
        let n = n.min(MAX_BLOCK);
        for (a, dry) in self.a.iter_mut().zip(&self.dry) {
            for (x, d) in a[..n].iter_mut().zip(&dry[..n]) {
                *x = *d * self.input_gain;
            }
        }
        for stream in &mut self.streams {
            {
                let mut ins: [&[f32]; MAX_CHANNELS] = [&[]; MAX_CHANNELS];
                let mut outs: [&mut [f32]; MAX_CHANNELS] = Default::default();
                for (slot, a) in ins.iter_mut().zip(&self.a) {
                    *slot = &a[..n];
                }
                for (slot, b) in outs.iter_mut().zip(self.b.iter_mut()) {
                    *slot = &mut b[..n];
                }
                stream.process_block(&ins[..self.channels], &mut outs[..self.channels]);
            }
            std::mem::swap(&mut self.a, &mut self.b);
        }
        for (a, dry) in self.a.iter_mut().zip(&self.dry) {
            for (x, d) in a[..n].iter_mut().zip(&dry[..n]) {
                *x = (*x * self.output_gain) * self.mix + *d * (1.0 - self.mix);
            }
        }
    }

    /// Process `io` in place: one slice per channel (the first [`channels`](Self::channels) are
    /// used), all the same length, any length.
    pub fn process_block(&mut self, io: &mut [&mut [f32]]) {
        let len = io.first().map_or(0, |c| c.len());
        let mut at = 0;
        while at < len {
            let n = (len - at).min(MAX_BLOCK);
            for (ch, buf) in io.iter().enumerate().take(self.channels) {
                self.dry[ch][..n].copy_from_slice(&buf[at..at + n]);
            }
            self.run_chunk(n);
            for (ch, buf) in io.iter_mut().enumerate().take(self.channels) {
                buf[at..at + n].copy_from_slice(&self.a[ch][..n]);
            }
            at += n;
        }
    }
}
