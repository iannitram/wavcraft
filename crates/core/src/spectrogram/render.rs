use rayon::prelude::*;

use super::analysis::{Analysis, Samples};
use super::overview::Overview;
use super::params::{Columns, MAX_SIDE, SpectrogramParams};

/// Render `cols` x `rows` levels (0..=255) for channel data `samples` over the frame range
/// `[start, end)`. The result is row-major with row 0 at the top (highest frequency), ready to
/// become an image. Anything that cannot be analysed (no samples, a broken range) renders as 0.
///
/// A column spanning more than one FFT window shows the loudest level across its whole span;
/// take the range from [`Columns::covering`] to keep those columns still while scrolling.
pub fn render(samples: &[f32], sample_rate: u32, start: f64, end: f64, cols: usize, rows: usize, p: &SpectrogramParams) -> Vec<u8> {
    render_columns(samples, sample_rate, Columns { start, end, cols }, rows, p, None)
}

/// [`render`] for `columns`, reading what it can from `overview`: the same picture, sooner once
/// a column spans [`BLOCK_HOPS`](super::BLOCK_HOPS) FFTs or more. The overview must have been built from these
/// `samples`; one built for another length, FFT length or dB scale is left unused.
pub fn render_columns(
    samples: &[f32],
    sample_rate: u32,
    columns: Columns,
    rows: usize,
    p: &SpectrogramParams,
    overview: Option<&Overview>,
) -> Vec<u8> {
    render_columns_from(samples, sample_rate, columns, rows, p, overview)
}

/// [`render_columns`] over any [`Samples`]: only the windows the picture needs are read.
pub fn render_columns_from<S: Samples + ?Sized>(
    samples: &S,
    sample_rate: u32,
    columns: Columns,
    rows: usize,
    p: &SpectrogramParams,
    overview: Option<&Overview>,
) -> Vec<u8> {
    let Columns { start, end, cols } = columns;
    let (cols, rows) = (cols.min(MAX_SIDE), rows.min(MAX_SIDE));
    let mut image = vec![0u8; cols * rows];
    let per_col = (end - start) / cols.max(1) as f64;
    if cols == 0
        || rows == 0
        || samples.is_empty()
        || sample_rate == 0
        || !start.is_finite()
        || !end.is_finite()
        || !per_col.is_finite()
        || end <= start
    {
        return image;
    }
    let n = p.fft_len();
    let analysis = Analysis::new(p);
    let overview = overview.filter(|o| o.serves(samples.len(), p));
    // Which FFT bins each row covers: [first, last), at least one bin.
    let bin_hz = sample_rate as f32 / n as f32;
    let half = n / 2;
    let bands: Vec<(usize, usize)> = (0..rows)
        .map(|r| {
            let top = p.row_edge_hz(r, rows, sample_rate) / bin_hz;
            let bottom = p.row_edge_hz(r + 1, rows, sample_rate) / bin_hz;
            let first = (bottom.floor().max(0.0) as usize).min(half);
            let last = (top.ceil().max(0.0) as usize).clamp(first + 1, half + 1);
            (first, last)
        })
        .collect();
    // Zoomed out: the grid's FFTs are centred on the odd multiples of half a hop, so a column
    // that starts and ends on a hop (see `Columns`) holds a whole number of them, evenly inside
    // it. Only those whose window reaches the file are computed, however wide the request.
    let hop = analysis.hop() as i64;
    let grid_end = analysis.grid_end(samples.len());
    let grid_index = |frame: f64| (frame / hop as f64 - 0.5).ceil() as i64;

    // Column-major while computing (each column is its own FFTs), transposed to rows at the end.
    let mut by_column = vec![0u8; cols * rows];
    by_column.par_chunks_mut(rows).enumerate().for_each_init(
        || (analysis.analyser(), vec![0u8; half + 1]),
        |(analyser, held), (c, column)| {
            analyser.peaks.fill(0.0);
            // The loudest level per bin of the overview's blocks inside this column, if any.
            held.fill(0);
            if per_col > n as f64 {
                let from = grid_index(start + c as f64 * per_col).max(-1);
                let to = grid_index(start + (c + 1) as f64 * per_col).min(grid_end);
                let read = overview.map_or(from..from, |o| o.fold(from, to, held));
                for g in (from..read.start).chain(read.end..to) {
                    analyser.add(samples, g * hop - hop / 2);
                }
            } else {
                let centre = start + (c as f64 + 0.5) * per_col;
                analyser.add(samples, (centre.floor() as i64).saturating_sub(hop));
            }
            for (level, (lo, hi)) in column.iter_mut().zip(&bands) {
                let peak = analyser.peaks.get(*lo..*hi).unwrap_or(&[]).iter().copied().fold(0.0f32, f32::max);
                let read = held.get(*lo..*hi).unwrap_or(&[]).iter().copied().max().unwrap_or(0);
                *level = analysis.level(peak).max(read);
            }
        },
    );
    for (r, row) in image.chunks_mut(cols).enumerate() {
        for (c, px) in row.iter_mut().enumerate() {
            *px = by_column.get(c * rows + r).copied().unwrap_or(0);
        }
    }
    image
}
