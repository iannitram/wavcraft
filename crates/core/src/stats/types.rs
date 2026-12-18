use std::ops::Range;

/// Magnitude at or above which a sample counts as at full scale (a 16-bit 32767 is 0.99997).
pub const CLIP_LEVEL: f32 = 0.9999;
/// Fewest consecutive full-scale samples that make a possibly clipped run.
pub const MIN_CLIP_RUN: u64 = 2;
/// Default RMS window.
pub const DEFAULT_RMS_WINDOW_MS: u32 = 50;
/// Run starts kept per channel (the counts go on past it).
pub const MAX_CLIP_RUNS_KEPT: usize = 100_000;
/// Frames read from the document at a time.
pub const SCAN_CHUNK_FRAMES: usize = 65_536;

/// Linear amplitude to dBFS (`-inf` for 0).
pub fn to_db(x: f64) -> f64 {
    if x <= 0.0 { f64::NEG_INFINITY } else { 20.0 * x.log10() }
}

/// Which wave reads 0 dB in the RMS figures (roadmap A315). A full-scale square wave has RMS 1.0;
/// a full-scale sine has RMS 1/sqrt(2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RmsReference {
    /// 0 dB is a full-scale square wave, i.e. plain dBFS of the RMS value (the default).
    #[default]
    Square,
    /// 0 dB is a full-scale sine wave: a full-scale sine reads 0 dB, a full-scale square +3.01 dB.
    Sine,
}

impl RmsReference {
    /// dB to add to a plain dBFS RMS figure so that this reference wave reads 0 dB.
    pub fn offset_db(self) -> f64 {
        match self {
            RmsReference::Square => 0.0,
            RmsReference::Sine => 20.0 * std::f64::consts::FRAC_1_SQRT_2.recip().log10(),
        }
    }

    /// An RMS value (linear, 1.0 = full-scale square) in dB relative to this reference
    /// (`-inf` for 0).
    pub fn db(self, rms: f64) -> f64 {
        to_db(rms) + self.offset_db()
    }
}

/// RMS settings (roadmap A315). The window and the DC option change what [`scan_with`](super::scan_with)
/// measures; the reference only changes how the RMS values are shown ([`RmsReference::db`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RmsSettings {
    pub window_ms: u32,
    /// Remove the mean (the window's own mean for window RMS, the whole range's for the total)
    /// before taking the RMS.
    pub account_for_dc: bool,
    pub reference: RmsReference,
}

impl Default for RmsSettings {
    fn default() -> RmsSettings {
        RmsSettings { window_ms: DEFAULT_RMS_WINDOW_MS, account_for_dc: false, reference: RmsReference::Square }
    }
}

/// The numbers for one channel.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStats {
    pub frames: u64,
    /// Largest magnitude, and the first frame (in the document) that has it.
    pub peak: f32,
    pub peak_frame: u64,
    pub min: f32,
    pub min_frame: u64,
    pub max: f32,
    pub max_frame: u64,
    /// Mean sample value, a fraction of full scale.
    pub dc_offset: f64,
    pub rms_min: f64,
    pub rms_max: f64,
    pub rms_avg: f64,
    pub rms_total: f64,
    /// RMS windows measured.
    pub windows: u64,
    pub clipped_runs: u64,
    pub clipped_samples: u64,
    /// First frame of each run, in order (at most [`MAX_CLIP_RUNS_KEPT`]).
    pub clip_starts: Vec<u64>,
    /// 0 for silence, 1..=24 for whole steps, 32 for float.
    pub bit_depth: u32,
}

impl ChannelStats {
    pub fn peak_db(&self) -> f64 {
        to_db(f64::from(self.peak))
    }
    pub fn dc_percent(&self) -> f64 {
        self.dc_offset * 100.0
    }
    pub fn rms_min_db(&self) -> f64 {
        to_db(self.rms_min)
    }
    pub fn rms_max_db(&self) -> f64 {
        to_db(self.rms_max)
    }
    pub fn rms_avg_db(&self) -> f64 {
        to_db(self.rms_avg)
    }
    pub fn rms_total_db(&self) -> f64 {
        to_db(self.rms_total)
    }
}

/// The statistics of a range of the document, every channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    /// The frames measured.
    pub range: Range<u64>,
    pub sample_rate: u32,
    pub window_frames: u64,
    pub channels: Vec<ChannelStats>,
    /// Per channel: loudest window RMS over the quietest non-silent one, in dB.
    pub dynamic_range_db: Vec<Option<f64>>,
}

impl Stats {
    /// The channel and frame of the loudest sample of all channels (the first on a tie).
    pub fn peak_location(&self) -> Option<(usize, u64)> {
        let mut best: Option<(usize, f32, u64)> = None;
        for (i, c) in self.channels.iter().enumerate() {
            if c.frames > 0 && best.is_none_or(|(_, p, _)| c.peak > p) {
                best = Some((i, c.peak, c.peak_frame));
            }
        }
        best.map(|(i, _, f)| (i, f))
    }

    /// Every possibly clipped run's first frame, all channels, sorted, each frame once.
    pub fn clip_starts(&self) -> Vec<u64> {
        let mut all: Vec<u64> = self.channels.iter().flat_map(|c| c.clip_starts.iter().copied()).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// The first clipped run that starts after `frame`.
    pub fn next_clip_after(&self, frame: u64) -> Option<u64> {
        self.clip_starts().into_iter().find(|&s| s > frame)
    }

    /// The last clipped run that starts before `frame`.
    pub fn prev_clip_before(&self, frame: u64) -> Option<u64> {
        self.clip_starts().into_iter().rev().find(|&s| s < frame)
    }

    /// One line per channel for the control channel and logs.
    pub fn summary(&self) -> String {
        let mut out = format!("range={}-{} rate={} window={}", self.range.start, self.range.end, self.sample_rate, self.window_frames);
        for (i, c) in self.channels.iter().enumerate() {
            let dr = self.dynamic_range_db.get(i).copied().flatten().map_or_else(|| "-".to_string(), |d| format!("{d:.2}"));
            out += &format!(
                " | ch{i} peak={:.6} peak_db={:.2} peak_frame={} min={:.6} max={:.6} dc_pct={:.4} rms_min_db={:.2} rms_max_db={:.2} rms_avg_db={:.2} rms_total_db={:.2} dyn_db={dr} clip_runs={} clip_samples={} bits={}",
                c.peak,
                c.peak_db(),
                c.peak_frame,
                c.min,
                c.max,
                c.dc_percent(),
                c.rms_min_db(),
                c.rms_max_db(),
                c.rms_avg_db(),
                c.rms_total_db(),
                c.clipped_runs,
                c.clipped_samples,
                c.bit_depth
            );
        }
        out
    }
}
