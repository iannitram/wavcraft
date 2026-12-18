use crate::settings::{MAX_SPEC_DB_RANGE, MIN_SPEC_DB_RANGE, SPEC_RESOLUTIONS, SpecWindow};

/// Most columns or rows one render produces; larger requests are clamped.
pub const MAX_SIDE: usize = 8192;

/// How to analyse and scale the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrogramParams {
    /// FFT length in frames; rounded to a power of two between 64 and 16384. Longer resolves
    /// pitch better, shorter resolves time better.
    pub fft_size: usize,
    /// Lowest frequency shown, in Hz.
    pub min_hz: f32,
    /// Highest frequency shown, in Hz; clamped to half the sample rate.
    pub max_hz: f32,
    /// Logarithmic frequency axis (speech-friendly) instead of linear.
    pub log_freq: bool,
    /// With `log_freq`: logarithmic only above the knee ([`crate::freq_axis::PARTIAL_KNEE_HZ`]),
    /// linear below it.
    pub partial_log: bool,
    /// Level drawn as 0, in dBFS.
    pub floor_db: f32,
    /// Level drawn as 255, in dBFS. A full-scale sine reads 0 dBFS.
    pub ceil_db: f32,
    /// The window each FFT is taken through.
    pub window: SpecWindow,
}

impl Default for SpectrogramParams {
    fn default() -> Self {
        SpectrogramParams {
            fft_size: 2048,
            min_hz: 40.0,
            max_hz: 24_000.0,
            log_freq: true,
            partial_log: false,
            floor_db: -100.0,
            ceil_db: 0.0,
            window: SpecWindow::Hann,
        }
    }
}

/// The `n` window coefficients of `kind` (periodic form, the one for spectral analysis): a sum of
/// cosines, `w[i] = a0 - a1 cos(2πi/n) + a2 cos(4πi/n) - a3 cos(6πi/n)`.
pub fn window_coefficients(kind: SpecWindow, n: usize) -> Vec<f32> {
    let a: &[f32] = match kind {
        SpecWindow::Hann => &[0.5, 0.5],
        SpecWindow::Hamming => &[0.54, 0.46],
        SpecWindow::Blackman => &[0.42, 0.5, 0.08],
        SpecWindow::BlackmanHarris => &[0.35875, 0.48829, 0.14128, 0.01168],
        SpecWindow::Rectangular => &[1.0],
    };
    (0..n)
        .map(|i| {
            let phase = std::f32::consts::TAU * i as f32 / n as f32;
            a.iter().enumerate().map(|(k, c)| if k % 2 == 0 { *c } else { -*c } * (phase * k as f32).cos()).sum()
        })
        .collect()
}

/// The decibel range the display allows: the Preferences page's limits.
pub const MIN_RANGE_DB: f32 = MIN_SPEC_DB_RANGE as f32;
pub const MAX_RANGE_DB: f32 = MAX_SPEC_DB_RANGE as f32;

/// `size` moved `steps` places along [`SPEC_RESOLUTIONS`] (negative: fewer, finer in time), stopping
/// at the ends. A size that is not on the list counts as the nearest one at or above it.
pub fn step_fft_size(size: usize, steps: i32) -> usize {
    let sizes = SPEC_RESOLUTIONS.map(|n| n as usize);
    let at = sizes.iter().position(|s| *s >= size).unwrap_or(sizes.len() - 1) as i64;
    sizes[(at + i64::from(steps)).clamp(0, sizes.len() as i64 - 1) as usize]
}

/// The level (0..=255) a decibel value is drawn as: `floor_db` is 0, `ceil_db` is 255, linear
/// between, clamped. Not a number draws 0.
pub fn db_to_level(db: f32, floor_db: f32, ceil_db: f32) -> u8 {
    let span = (ceil_db - floor_db).max(1e-3);
    (((db - floor_db) / span).clamp(0.0, 1.0) * 255.0).round() as u8
}

impl SpectrogramParams {
    /// The decibel range drawn: `ceil_db - floor_db`.
    pub fn range_db(&self) -> f32 {
        self.ceil_db - self.floor_db
    }

    /// These with the loudest level kept and the quietest moved so `range` dB are drawn
    /// (clamped to [`MIN_RANGE_DB`]..=[`MAX_RANGE_DB`]; not a number changes nothing).
    pub fn with_range_db(self, range: f32) -> SpectrogramParams {
        if !range.is_finite() {
            return self;
        }
        SpectrogramParams { floor_db: self.ceil_db - range.clamp(MIN_RANGE_DB, MAX_RANGE_DB), ..self }
    }

    pub(super) fn fft_len(&self) -> usize {
        self.fft_size.clamp(64, 16_384).next_power_of_two().min(16_384)
    }

    /// The usable frequency range for `sample_rate`: `(low, high)` in Hz with `low < high`.
    pub fn range_hz(&self, sample_rate: u32) -> (f32, f32) {
        let axis = crate::freq_axis::FreqAxis::from_params(self).clamped(sample_rate);
        (axis.min_hz, axis.max_hz)
    }

    /// The frequency at the top edge of `row` of `rows` (row 0 is the top of the picture, the
    /// highest frequency; `row == rows` is the bottom edge).
    pub fn row_edge_hz(&self, row: usize, rows: usize, sample_rate: u32) -> f32 {
        let axis = crate::freq_axis::FreqAxis::from_params(self).clamped(sample_rate);
        let t = if rows == 0 { 0.0 } else { 1.0 - (row.min(rows) as f32 / rows as f32) };
        axis.hz_at_fraction(t)
    }
}

/// Whole picture columns on a grid fixed to the file: the range and column count to hand
/// [`render`](super::render) so that a column shows the same audio wherever the view has scrolled to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Columns {
    /// First frame of the first column: at or before the view's start.
    pub start: f64,
    /// One past the last frame of the last column: at or after the view's end.
    pub end: f64,
    /// How many columns that is; never more than [`MAX_SIDE`].
    pub cols: usize,
}

impl Columns {
    /// The columns covering the view `[start, end)` when one column should span about `per_col`
    /// frames. Column edges are multiples of the column's width counted from the start of the
    /// file, not from the view. Zoomed out, the width is rounded to a whole number of FFT hops
    /// (so it can differ from `per_col` by up to a quarter), which gives every column the same
    /// number of FFTs. A request that makes no sense has no columns.
    pub fn covering(start: f64, end: f64, per_col: f64, p: &SpectrogramParams) -> Columns {
        let none = Columns { start, end, cols: 0 };
        if !start.is_finite() || !end.is_finite() || !per_col.is_finite() || end <= start || per_col <= 0.0 {
            return none;
        }
        let n = p.fft_len() as f64;
        let width = if per_col > n { (per_col / (n / 2.0)).round() * (n / 2.0) } else { per_col };
        let first = (start / width).floor() * width;
        let cols = ((end - first) / width).ceil().clamp(1.0, MAX_SIDE as f64);
        let last = first + cols * width;
        if first.is_finite() && last.is_finite() && cols.is_finite() { Columns { start: first, end: last, cols: cols as usize } } else { none }
    }
}
