use wavcraft_core::resample::{Quality, Resampler};

/// Converts file-rate blocks to the output rate, keeping only the file frames still needed.
pub(super) struct Converter {
    resampler: Resampler,
    /// Per channel, the file-rate frames from absolute file frame `base` onward.
    src: Vec<Vec<f32>>,
    base: u64,
    next_out: u64,
}

impl Converter {
    pub(super) fn new(file_rate: u32, out_rate: u32, channels: usize) -> Converter {
        Converter {
            resampler: Resampler::new(file_rate, out_rate, Quality::High),
            src: (0..channels).map(|_| Vec::new()).collect(),
            base: 0,
            next_out: 0,
        }
    }

    /// The file frame count held so far.
    pub(super) fn have_until(&self) -> u64 {
        self.base + self.src.first().map_or(0, Vec::len) as u64
    }

    /// The file frame count that must be held before `count` (at least 1) output frames can be made.
    pub(super) fn need_until(&self, count: usize) -> u64 {
        let last_x = self.resampler.doc_position(0.0, self.next_out + count as u64 - 1);
        (last_x + self.resampler.half_width()).floor() as u64 + 1
    }

    pub(super) fn push_source(&mut self, bufs: &[Vec<f32>]) {
        for (held, block) in self.src.iter_mut().zip(bufs) {
            held.extend_from_slice(block);
        }
    }

    /// Make `count` output frames into `inter` (interleaved), then drop file frames no longer needed.
    pub(super) fn make(&mut self, count: usize, inter: &mut [f32]) {
        let channels = self.src.len();
        for i in 0..count {
            let x = self.resampler.doc_position(0.0, self.next_out + i as u64);
            for c in 0..channels {
                let value = self.resampler.sample_with(x, |k| {
                    usize::try_from(k - self.base as i64).ok().and_then(|j| self.src.get(c).and_then(|ch| ch.get(j))).copied().unwrap_or(0.0)
                });
                if let Some(slot) = inter.get_mut(i * channels + c) {
                    *slot = value;
                }
            }
        }
        self.next_out += count as u64;
        let keep = ((self.resampler.doc_position(0.0, self.next_out) - self.resampler.half_width()).floor() as i64 - 1).max(0) as u64;
        if keep > self.base {
            let n = (keep - self.base) as usize;
            for ch in &mut self.src {
                ch.drain(..n.min(ch.len()));
            }
            self.base += n as u64;
        }
    }
}
