use crate::spectrogram::Samples;
use crate::stats::{CLIP_LEVEL, MIN_CLIP_RUN};

/// Frames read per step of a scan.
pub const CHUNK_FRAMES: usize = 65_536;
/// Most findings one scan keeps. Past this the report is [`Report::truncated`].
pub const MAX_FINDINGS: usize = 100_000;

impl Samples for &[f32] {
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

/// What a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Clipping,
    TruePeak,
    DcOffset,
    DeadAir,
    LoudnessDrift,
    MainsHum,
    Plosive,
}

/// How bad a finding is. Clipping and true peak are errors; the rest are warnings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Warning,
    Error,
}

/// One thing a scan found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finding {
    pub kind: Kind,
    pub severity: Severity,
    /// The channel, or `None` when the finding covers every channel (dead air, loudness drift).
    pub channel: Option<usize>,
    /// First frame of the finding.
    pub start: u64,
    /// One past the last frame.
    pub end: u64,
    /// Clipping: the largest magnitude in the run (linear). True peak: the highest interpolated
    /// peak over the finding (dBTP), measured by the soundcraft meter that `loudness::measure`
    /// reads. DC offset: the mean over the region (linear). Dead air: the loudest sample in
    /// it (dBFS). Loudness drift: the largest distance of a short-term reading from the integrated
    /// loudness (LU), signed: positive when louder than the file, negative when quieter. Mains
    /// hum: the fundamental (Hz). Plosive: the loudest low-band frame RMS (dBFS).
    pub value: f64,
    /// True peak: the largest local intersample excess in dB over the finding's range: for each
    /// frame, the true peak there (the scan detector's measure) minus the largest `|sample|` in
    /// that frame's interpolation window. 0.0 for every other kind, unused.
    pub excess_db: f64,
}

/// What a scan found.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The findings, in frame order (then channel).
    pub findings: Vec<Finding>,
    /// The scan found more than [`MAX_FINDINGS`] and kept the first ones.
    pub truncated: bool,
}

/// The detector settings. [`Config::new`] gives the defaults Episode Check uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    /// Sample rate of the source, in Hz. Millisecond settings are converted with it.
    pub sample_rate: u32,
    /// Samples at or above this magnitude count as clipped.
    pub clip_level: f32,
    /// Fewest consecutive clipped samples that make a finding.
    pub min_clip_run: u64,
    /// True peak ceiling, dBTP.
    pub true_peak_ceiling_dbtp: f64,
    /// Over-ceiling stretches closer together than this (ms) merge into one finding.
    pub true_peak_merge_ms: u32,
    /// Length of each DC window, ms.
    pub dc_window_ms: u32,
    /// DC window means at least this large (linear, of full scale) are DC.
    pub dc_threshold: f64,
    /// Shortest DC stretch reported, ms.
    pub dc_min_ms: u32,
    /// Dead air is quieter than this on every channel (dBFS).
    pub silence_threshold_db: f64,
    /// Shortest dead air reported, ms.
    pub silence_min_ms: u32,
    /// Short-term loudness this far from the integrated loudness (LU) is drift.
    pub drift_lu: f64,
    /// Shortest loudness drift reported, s.
    pub drift_min_s: u32,
    /// Mains fundamentals tried, Hz.
    pub hum_hz: [f64; 2],
    /// Harmonics (of 1x to 5x) that must stand out for a window to count as hum.
    pub hum_harmonics: u32,
    /// How far (dB) a harmonic must stand over the median of the bins around it.
    pub hum_margin_db: f64,
    /// Shortest hum reported, ms.
    pub hum_min_ms: u32,
    /// Plosive energy is measured below this frequency, Hz.
    pub plosive_band_hz: f64,
    /// Plosive analysis frame, ms.
    pub plosive_frame_ms: u32,
    /// Low-band RMS must be this many times the RMS of the rest of the spectrum, and of the local
    /// median low-band RMS (linear).
    pub plosive_ratio: f32,
    /// Shortest plosive burst reported, ms.
    pub plosive_min_ms: u32,
}

impl Config {
    /// The defaults: clipping at [`CLIP_LEVEL`], true peak over -1 dBTP, DC windows of 20 ms at
    /// 0.02 (-34 dBFS) held for 200 ms, dead air under -60 dBFS for 3 s, loudness drift of 6 LU for
    /// 10 s, hum of 3 harmonics 15 dB up held for 1 s, and plosives 4x (12 dB) over their
    /// surroundings in the band under 120 Hz for 20 ms.
    pub fn new(sample_rate: u32) -> Config {
        Config {
            sample_rate,
            clip_level: CLIP_LEVEL,
            min_clip_run: MIN_CLIP_RUN,
            true_peak_ceiling_dbtp: -1.0,
            true_peak_merge_ms: 10,
            dc_window_ms: 20,
            dc_threshold: 0.02,
            dc_min_ms: 200,
            silence_threshold_db: -60.0,
            silence_min_ms: 3_000,
            drift_lu: 6.0,
            drift_min_s: 10,
            hum_hz: [50.0, 60.0],
            hum_harmonics: 3,
            hum_margin_db: 15.0,
            hum_min_ms: 1_000,
            plosive_band_hz: 120.0,
            plosive_frame_ms: 10,
            plosive_ratio: 4.0,
            plosive_min_ms: 20,
        }
    }

    /// `ms` milliseconds in frames.
    pub(super) fn ms(&self, ms: u32) -> u64 {
        u64::from(self.sample_rate) * u64::from(ms) / 1_000
    }
}
