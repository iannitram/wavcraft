use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use super::monitor::MonitorRing;

/// A lock-free single-producer, single-consumer queue of `f32` samples (interleaved frames).
///
/// The producer is the audio callback; the consumer is the writer thread. Samples live in
/// atomics, so there is no `unsafe`. When the queue is full the producer drops whole frames and
/// counts them; it never waits.
pub struct Ring {
    slots: Box<[AtomicU32]>,
    channels: usize,
    /// Next sample the consumer reads (counts samples since the start, never wraps in practice).
    head: AtomicU64,
    /// Next sample the producer writes.
    tail: AtomicU64,
    dropped_frames: AtomicU64,
    /// While set, `push` discards what it is given (a pause: not a drop, not counted).
    paused: AtomicBool,
    /// Largest absolute sample since the last [`Ring::take_peak`], as the bits of a non-negative
    /// `f32` (which order like integers).
    peak: AtomicU32,
    /// Software input monitoring (C025): every frame the input callback pushes is also copied
    /// here, before the pause check, so the performer hears the input while a punch-in waits.
    monitor: Option<Arc<MonitorRing>>,
    /// The input latency the device reported, in microseconds (0: it did not say). Set by the
    /// input callback from the stream timestamps (C010).
    reported_latency_us: AtomicU64,
}

impl Ring {
    /// A ring holding up to `frames` frames of `channels` samples.
    pub fn new(frames: usize, channels: u16) -> Arc<Ring> {
        Ring::with_monitor(frames, channels, None)
    }

    /// [`Ring::new`] that also feeds `monitor` (its channel count must be `channels`).
    pub fn with_monitor(frames: usize, channels: u16, monitor: Option<Arc<MonitorRing>>) -> Arc<Ring> {
        let channels = usize::from(channels.max(1));
        let slots = (0..frames.max(1) * channels).map(|_| AtomicU32::new(0)).collect();
        Arc::new(Ring {
            slots,
            channels,
            head: AtomicU64::new(0),
            tail: AtomicU64::new(0),
            dropped_frames: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            peak: AtomicU32::new(0),
            monitor: monitor.filter(|m| m.channels() == channels),
            reported_latency_us: AtomicU64::new(0),
        })
    }

    /// Producer side: the latency the device reports for this input, in microseconds.
    pub fn set_reported_latency_us(&self, us: u64) {
        self.reported_latency_us.store(us, Ordering::Relaxed);
    }

    /// The input latency the device reported, if it did (C010).
    pub fn reported_latency_us(&self) -> Option<u64> {
        Some(self.reported_latency_us.load(Ordering::Relaxed)).filter(|v| *v > 0)
    }

    /// Producer side: queue whole frames from `samples` (a trailing partial frame is ignored).
    /// Returns the frames queued; the rest are counted as dropped.
    pub fn push(&self, samples: &[f32]) -> usize {
        let ch = self.channels;
        let frames = samples.len() / ch;
        if let Some(m) = &self.monitor {
            m.push(samples);
        }
        if self.paused.load(Ordering::Relaxed) {
            return 0;
        }
        let cap = self.slots.len() as u64;
        let (tail, head) = (self.tail.load(Ordering::Relaxed), self.head.load(Ordering::Acquire));
        let free_frames = (cap - (tail - head)) as usize / ch;
        let take = frames.min(free_frames);
        let mut peak = 0u32;
        for (i, s) in samples[..take * ch].iter().enumerate() {
            let bits = s.abs().to_bits();
            peak = peak.max(if s.is_nan() { 0 } else { bits });
            self.slots[((tail + i as u64) % cap) as usize].store(s.to_bits(), Ordering::Relaxed);
        }
        self.tail.store(tail + (take * ch) as u64, Ordering::Release);
        if peak > 0 {
            self.peak.fetch_max(peak, Ordering::Relaxed);
        }
        if take < frames {
            self.dropped_frames.fetch_add((frames - take) as u64, Ordering::Relaxed);
        }
        take
    }

    /// Consumer side: move up to `max_frames` frames into `out` (appended). Returns the frames moved.
    pub fn pop(&self, out: &mut Vec<f32>, max_frames: usize) -> usize {
        let ch = self.channels;
        let cap = self.slots.len() as u64;
        let (head, tail) = (self.head.load(Ordering::Relaxed), self.tail.load(Ordering::Acquire));
        let frames = (((tail - head) as usize) / ch).min(max_frames);
        out.reserve(frames * ch);
        for i in 0..(frames * ch) as u64 {
            out.push(f32::from_bits(self.slots[((head + i) % cap) as usize].load(Ordering::Relaxed)));
        }
        self.head.store(head + (frames * ch) as u64, Ordering::Release);
        frames
    }

    pub fn is_empty(&self) -> bool {
        self.head.load(Ordering::Acquire) == self.tail.load(Ordering::Acquire)
    }

    /// Frames dropped so far because the writer fell behind.
    pub fn dropped_frames(&self) -> u64 {
        self.dropped_frames.load(Ordering::Relaxed)
    }

    /// Pause or resume the take (C029): while paused the input is discarded, so the file holds
    /// only what was recorded. Not a drop: `dropped_frames` does not count it.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Frames accepted into the queue since the start (the file's length once the writer has
    /// caught up). At a resume this is where the new stretch begins in the file.
    pub fn accepted_frames(&self) -> u64 {
        self.tail.load(Ordering::Acquire) / self.channels as u64
    }

    /// The largest absolute sample since the last call (0.0 to above 1.0 when it clipped).
    pub fn take_peak(&self) -> f32 {
        f32::from_bits(self.peak.swap(0, Ordering::Relaxed))
    }

    pub fn channels(&self) -> usize {
        self.channels
    }
}
