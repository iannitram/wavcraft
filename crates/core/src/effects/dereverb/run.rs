//! Stateful STFT runner and late-reverb spectral gain estimator for [`super::DeReverb`].

use std::collections::VecDeque;
use std::io;

use rustfft::num_complex::Complex32;

use super::OVER_SUBTRACT;
use crate::doc::DocState;
use crate::effects::Run;
use crate::stft::{Placement, Stft};

/// Stateful offline runner for [`super::DeReverb`].
pub(super) struct DeReverbRun {
    pub(super) doc: DocState,
    pub(super) channels: Vec<usize>,
    /// The frame grid origin: the start of the range.
    pub(super) grid: u64,
    /// The document frame of the next chunk (counted here: the first-frame argument is not used).
    pub(super) pos: u64,
    pub(super) stft: Stft,
    pub(super) amount: f32,
    /// Frames between the current frame and the one the tail estimate is taken from.
    pub(super) delay: usize,
    /// Power decay over `delay` frames.
    pub(super) decay: f32,
    pub(super) floor_pow: f32,
    pub(super) smoothing: f32,
    pub(super) smooth_frames: usize,
}

/// What the estimator remembers from earlier frames, for one channel.
struct FrameState {
    /// Power spectra of the latest `delay + 2` frames, oldest first.
    powers: VecDeque<Vec<f32>>,
    /// Gains of the latest `smooth_frames + 1` frames, oldest first.
    gains: VecDeque<Vec<f32>>,
}

impl DeReverbRun {
    /// Frames re-analysed before a chunk so the estimator state is exact.
    fn warmup(&self) -> usize {
        self.delay + 1 + self.smooth_frames
    }

    /// Estimates late-reverb power per bin and applies smoothed suppression gains to `spec`.
    fn modify(&self, st: &mut FrameState, spec: &mut [Complex32]) {
        let bins = spec.len();
        let power: Vec<f32> = spec.iter().map(|c| c.norm_sqr()).collect();
        st.powers.push_back(power);
        if st.powers.len() > self.delay + 2 {
            st.powers.pop_front();
        }
        let mut gain = vec![1.0f32; bins];
        if st.powers.len() == self.delay + 2 {
            let cur = &st.powers[self.delay + 1];
            let (a, b, c) = (&st.powers[0], &st.powers[1], &st.powers[2]);
            // Both powers are averaged over three neighbouring bins, so one noisy bin does not
            // decide its own gain.
            let blur = |v: &dyn Fn(usize) -> f32, i: usize| {
                let (lo, hi) = (i.saturating_sub(1), (i + 1).min(bins - 1));
                (v(lo) + v(i) + v(hi)) / 3.0
            };
            for (i, g) in gain.iter_mut().enumerate() {
                let late = OVER_SUBTRACT * self.decay * blur(&|j| (a[j] + b[j] + c[j]) / 3.0, i);
                let total = blur(&|j| cur[j], i);
                let ratio = (late / (total + 1e-20)).min(1.0);
                *g = (1.0 - self.amount * ratio).max(self.floor_pow).sqrt();
            }
        }
        // Light smoothing across neighbouring bins.
        if self.smoothing > 0.0 && bins > 2 {
            let raw = gain.clone();
            for i in 1..bins - 1 {
                let blur = 0.25 * raw[i - 1] + 0.5 * raw[i] + 0.25 * raw[i + 1];
                gain[i] = (1.0 - self.smoothing) * raw[i] + self.smoothing * blur;
            }
        }
        // Over time: rise at once, fall slowly.
        st.gains.push_back(gain.clone());
        if st.gains.len() > self.smooth_frames + 1 {
            st.gains.pop_front();
        }
        let count = st.gains.len() as f32;
        for (i, (g, s)) in gain.iter_mut().zip(spec.iter_mut()).enumerate() {
            let mean = st.gains.iter().map(|f| f[i]).sum::<f32>() / count;
            *g = g.max(mean);
            *s *= *g;
        }
    }
}

impl Run for DeReverbRun {
    /// Processes one chunk of `output` using STFT analysis with document warm-up context.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        let len = input.first().map_or(0, |c| c.len());
        let n = self.stft.size() as i64;
        let hop = self.stft.hop() as i64;
        let warmup = self.warmup();
        // Audio the frames of this chunk and its warm-up touch.
        let from = (self.pos as i64 - n - (warmup as i64 + 1) * hop).max(0);
        let to = (self.pos as i64 + len as i64 + n).min(self.doc.len_frames() as i64).max(from);
        let mut ctx_audio = vec![0.0f32; (to - from) as usize];
        for (slot, o) in self.channels.iter().zip(output.iter_mut()) {
            ctx_audio.iter_mut().for_each(|v| *v = 0.0);
            let got = self.doc.read(*slot, from as u64, &mut ctx_audio)?;
            ctx_audio.truncate(got);
            let place = Placement { input_abs: from, out_abs: self.pos as i64, grid: self.grid as i64, warmup };
            let mut st = FrameState { powers: Default::default(), gains: Default::default() };
            self.stft.process(&ctx_audio, &mut o[..len], place, |spec| self.modify(&mut st, spec));
            ctx_audio.resize((to - from) as usize, 0.0);
        }
        self.pos += len as u64;
        Ok(())
    }
}
