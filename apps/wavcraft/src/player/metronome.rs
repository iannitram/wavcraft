//! Metronome configuration, count-in calculation, and click-grid rendering.

use std::sync::atomic::Ordering;

use wavcraft_core::tempo::Tempo;

use super::{Metronome, Player};

impl Player {
    /// Set the metronome and the document's tempo it follows. Takes effect at once, also while playing.
    pub fn set_metronome(&self, metronome: Metronome, tempo: Tempo) {
        *self.metronome.lock().unwrap_or_else(|e| e.into_inner()) = metronome;
        let s = &self.shared;
        s.metro_on.store(metronome.on, Ordering::Relaxed);
        s.metro_volume.store(metronome.volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        s.metro_numerator.store(tempo.numerator, Ordering::Relaxed);
        s.metro_beat_secs.store(tempo.beat_seconds().to_bits(), Ordering::Relaxed);
    }

    pub fn metronome(&self) -> Metronome {
        *self.metronome.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Count-in frames (file frames) before a Play: 0 unless the metronome is on with bars of count-in.
    pub(super) fn count_in_frames(&self) -> f64 {
        let m = self.metronome();
        let rate = self.shared.rate.load(Ordering::Acquire);
        if !m.on || m.count_in_bars == 0 || rate == 0 {
            return 0.0;
        }
        let beat = f64::from_bits(self.shared.metro_beat_secs.load(Ordering::Relaxed)) * f64::from(rate);
        let numerator = f64::from(self.shared.metro_numerator.load(Ordering::Relaxed).max(1));
        f64::from(m.count_in_bars) * numerator * beat
    }

    /// The frames (file frames, from `from`) where the metronome's clicks start, on the grid the mixer
    /// uses (at most two minutes). The control channel's check, which needs no sound device.
    pub fn render_clicks(&self, from: usize, to: usize) -> Vec<usize> {
        let rate = self.shared.rate.load(Ordering::Acquire);
        let beat = f64::from_bits(self.shared.metro_beat_secs.load(Ordering::Relaxed)) * f64::from(rate);
        let to = to.min(from + 120 * rate as usize);
        if !self.shared.metro_on.load(Ordering::Relaxed) || rate == 0 || beat <= 0.0 || to <= from {
            return Vec::new();
        }
        let mut n = (from as f64 / beat).ceil() as u64;
        let mut onsets = Vec::new();
        loop {
            let at = (n as f64 * beat).round();
            if at >= to as f64 {
                break;
            }
            onsets.push(at as usize);
            n += 1;
        }
        onsets
    }
}
