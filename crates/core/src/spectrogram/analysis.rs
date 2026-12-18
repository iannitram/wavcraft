use std::sync::Arc;

use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};

use super::params::{SpectrogramParams, db_to_level, window_coefficients};

/// What every FFT of one set of parameters shares: the transform, its window and the dB scale.
pub(super) struct Analysis {
    fft: Arc<dyn Fft<f32>>,
    /// The window, as long as the FFT.
    pub(super) window: Vec<f32>,
    /// `steps[k]` is the smallest squared magnitude drawn as level `k + 1`; not a number where no
    /// magnitude reaches that level.
    pub(super) steps: Vec<f32>,
}

impl Analysis {
    pub(super) fn new(p: &SpectrogramParams) -> Analysis {
        let n = p.fft_len();
        let window = window_coefficients(p.window, n);
        // Scaled so a full-scale sine reads 0 dBFS.
        let gain = 2.0 / window.iter().sum::<f32>().max(f32::MIN_POSITIVE);
        let scale = |peak: f32| db_to_level(10.0 * (peak * gain * gain).max(1e-20).log10(), p.floor_db, p.ceil_db);
        // The scale as a table of steps, found by bisection over the bit patterns of the positive
        // floats (which sort like the floats). A table cannot put a louder sound below a quieter
        // one, whatever `log10` does in its last bit, and that is what lets the loudest level of
        // some FFTs be kept in place of their loudest magnitude (see `Overview`).
        let mut low = 0u32;
        let steps = (1..=255u8)
            .map(|level| {
                let mut high = f32::INFINITY.to_bits();
                if scale(f32::from_bits(high)) < level {
                    return f32::NAN;
                }
                while low < high {
                    let mid = low + (high - low) / 2;
                    if scale(f32::from_bits(mid)) >= level { high = mid } else { low = mid + 1 }
                }
                f32::from_bits(low)
            })
            .collect();
        Analysis { fft: FftPlanner::new().plan_fft_forward(n), window, steps }
    }

    /// The level (0..=255) drawn for the squared magnitude `peak`.
    pub(super) fn level(&self, peak: f32) -> u8 {
        self.steps.partition_point(|step| *step <= peak) as u8
    }

    pub(super) fn analyser(&self) -> Analyser<'_> {
        Analyser::new(self.fft.clone(), &self.window)
    }

    /// Frames between two FFTs of the zoomed-out grid: half a window. FFT `g` of the grid is
    /// centred on frame `(g + 0.5) * hop`.
    pub(super) fn hop(&self) -> usize {
        (self.window.len() / 2).max(1)
    }

    /// One past the last FFT of the grid whose window can reach a file of `frames` frames. The
    /// first that can is -1.
    pub(super) fn grid_end(&self, frames: usize) -> i64 {
        (frames / self.hop()) as i64 + 2
    }
}

/// Where one channel's samples come from: a slice in memory, or the document store read a
/// chunk at a time (so an hour of audio never has to sit in RAM to be analysed).
pub trait Samples: Sync {
    /// Length in frames.
    fn len(&self) -> usize;

    /// Whether there are no frames.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Fill `out` with the frames from `start`. The caller keeps `start + out.len()` within
    /// [`len`](Self::len). A source that cannot read should fill with silence.
    fn read(&self, start: usize, out: &mut [f32]);
}

impl Samples for [f32] {
    fn len(&self) -> usize {
        <[f32]>::len(self)
    }

    fn read(&self, start: usize, out: &mut [f32]) {
        match self.get(start..start.saturating_add(out.len())) {
            Some(src) => out.copy_from_slice(src),
            None => out.fill(0.0),
        }
    }
}

/// One FFT after another over the same scratch memory, keeping the loudest level per bin.
pub(super) struct Analyser<'a> {
    fft: Arc<dyn Fft<f32>>,
    window: &'a [f32],
    frame: Vec<Complex32>,
    /// The window's samples as read, before the Hann window.
    input: Vec<f32>,
    scratch: Vec<Complex32>,
    /// The largest squared magnitude seen in each bin, 0 Hz to Nyquist, since it was last cleared.
    pub(super) peaks: Vec<f32>,
}

impl<'a> Analyser<'a> {
    fn new(fft: Arc<dyn Fft<f32>>, window: &'a [f32]) -> Analyser<'a> {
        let (n, scratch) = (window.len(), fft.get_inplace_scratch_len());
        Analyser {
            fft,
            window,
            frame: vec![Complex32::default(); n],
            input: vec![0.0; n],
            scratch: vec![Complex32::default(); scratch],
            peaks: vec![0.0; n / 2 + 1],
        }
    }

    /// Analyse the window of frames that begins at `first` and fold it into `peaks`. Frames
    /// outside the file, and samples that are not numbers, count as silence.
    pub(super) fn add<S: Samples + ?Sized>(&mut self, samples: &S, first: i64) {
        let n = self.window.len();
        // The part of the window inside the file is read; the rest stays silence.
        let lo = first.max(0);
        let hi = first.saturating_add(n as i64).min(samples.len() as i64);
        self.input.fill(0.0);
        if lo < hi {
            let (from, to) = ((lo - first) as usize, (hi - first) as usize);
            if let Some(dst) = self.input.get_mut(from..to) {
                samples.read(lo as usize, dst);
            }
        }
        for ((slot, w), v) in self.frame.iter_mut().zip(self.window).zip(&self.input) {
            *slot = Complex32::new(if v.is_finite() { v * w } else { 0.0 }, 0.0);
        }
        self.fft.process_with_scratch(&mut self.frame, &mut self.scratch);
        for (peak, bin) in self.peaks.iter_mut().zip(&self.frame) {
            *peak = peak.max(bin.norm_sqr());
        }
    }
}
