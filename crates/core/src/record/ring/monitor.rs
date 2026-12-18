use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// The path from the input callback to the output callback for software input monitoring (C025):
/// a lock-free single-producer, single-consumer queue of interleaved `f32` frames in atomics (no
/// `unsafe`). Neither side blocks, locks or allocates. It is small on purpose, so the delay it
/// can add is bounded: when the producer finds it full it drops the new frames, and when the
/// consumer finds more than three quarters of it waiting it skips the oldest down to a quarter;
/// both count as overflow. When the consumer wants more than is there it gets silence for the
/// rest and the shortfall is counted as an underrun (only once the input has started).
pub struct MonitorRing {
    slots: Box<[AtomicU32]>,
    channels: usize,
    /// Next sample the consumer reads. Written by the consumer only.
    head: AtomicU64,
    /// Next sample the producer writes. Written by the producer only.
    tail: AtomicU64,
    overflow_frames: AtomicU64,
    underrun_frames: AtomicU64,
    /// Frames the consumer has taken for playing (not counting silence).
    played_frames: AtomicU64,
}

impl MonitorRing {
    /// A ring of `frames` frames of `channels` samples (at least 4 frames).
    pub fn new(frames: usize, channels: u16) -> Arc<MonitorRing> {
        let channels = usize::from(channels.max(1));
        let slots = (0..frames.max(4) * channels).map(|_| AtomicU32::new(0)).collect();
        Arc::new(MonitorRing {
            slots,
            channels,
            head: AtomicU64::new(0),
            tail: AtomicU64::new(0),
            overflow_frames: AtomicU64::new(0),
            underrun_frames: AtomicU64::new(0),
            played_frames: AtomicU64::new(0),
        })
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// The capacity in frames.
    pub fn capacity_frames(&self) -> usize {
        self.slots.len() / self.channels
    }

    /// Producer side: queue whole frames; what does not fit is dropped and counted. Returns the
    /// frames queued.
    pub fn push(&self, samples: &[f32]) -> usize {
        let ch = self.channels;
        let frames = samples.len() / ch;
        let cap = self.slots.len() as u64;
        let (tail, head) = (self.tail.load(Ordering::Relaxed), self.head.load(Ordering::Acquire));
        let take = frames.min((cap - (tail - head)) as usize / ch);
        for (i, s) in samples[..take * ch].iter().enumerate() {
            self.slots[((tail + i as u64) % cap) as usize].store(s.to_bits(), Ordering::Relaxed);
        }
        self.tail.store(tail + (take * ch) as u64, Ordering::Release);
        if take < frames {
            self.overflow_frames.fetch_add((frames - take) as u64, Ordering::Relaxed);
        }
        take
    }

    /// Consumer side: fill `out` (whole frames; a trailing partial frame is zeroed) and return
    /// the frames that came from the queue; the rest of `out` is silence.
    pub fn pop_into(&self, out: &mut [f32]) -> usize {
        let ch = self.channels;
        let cap = self.slots.len() as u64;
        let (mut head, tail) = (self.head.load(Ordering::Relaxed), self.tail.load(Ordering::Acquire));
        let cap_frames = self.slots.len() / ch;
        let waiting = ((tail - head) as usize) / ch;
        if waiting > cap_frames * 3 / 4 {
            let skip = waiting - cap_frames / 4;
            head += (skip * ch) as u64;
            self.overflow_frames.fetch_add(skip as u64, Ordering::Relaxed);
        }
        let want = out.len() / ch;
        let got = (((tail - head) as usize) / ch).min(want);
        for (i, o) in out[..got * ch].iter_mut().enumerate() {
            *o = f32::from_bits(self.slots[((head + i as u64) % cap) as usize].load(Ordering::Relaxed));
        }
        out[got * ch..].iter_mut().for_each(|o| *o = 0.0);
        self.head.store(head + (got * ch) as u64, Ordering::Release);
        if got < want && tail > 0 {
            self.underrun_frames.fetch_add((want - got) as u64, Ordering::Relaxed);
        }
        self.played_frames.fetch_add(got as u64, Ordering::Relaxed);
        got
    }

    /// Frames waiting for the output.
    pub fn waiting_frames(&self) -> usize {
        ((self.tail.load(Ordering::Acquire) - self.head.load(Ordering::Acquire)) as usize) / self.channels
    }

    /// Frames dropped or skipped because the output did not keep up.
    pub fn overflow_frames(&self) -> u64 {
        self.overflow_frames.load(Ordering::Relaxed)
    }

    /// Frames the output asked for that had not arrived yet (heard as silence).
    pub fn underrun_frames(&self) -> u64 {
        self.underrun_frames.load(Ordering::Relaxed)
    }

    /// Frames handed to the output so far.
    pub fn played_frames(&self) -> u64 {
        self.played_frames.load(Ordering::Relaxed)
    }
}
