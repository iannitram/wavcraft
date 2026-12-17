//! The spectral frequency display: energy over time and frequency, rendered for whatever time
//! range and pixel size the screen asks for.
//!
//! Zoomed in (a pixel column spans one FFT window or less) each column is one windowed FFT
//! centred on its moment in the file. Zoomed out, a column shows the loudest level in each
//! frequency band across all the audio it spans: FFTs are taken half a window apart on a grid
//! fixed to the file, and each column keeps the per-bin maximum of the ones centred inside it.
//! Nothing falls between two columns, at the price that a view costs time in proportion to the
//! audio on screen.
//!
//! An [`Overview`] pays that price once per file: it keeps the per-bin maximum of every
//! [`BLOCK_HOPS`] FFTs of the grid, as levels. A column that holds whole blocks reads them and
//! runs FFTs only for the ends that stick out, and comes to the same picture.

mod analysis;
mod overview;
mod params;
mod render;
#[cfg(test)]
mod tests;

pub use analysis::Samples;
pub use overview::{BLOCK_HOPS, Overview};
pub use params::{Columns, MAX_RANGE_DB, MAX_SIDE, MIN_RANGE_DB, SpectrogramParams, db_to_level, step_fft_size, window_coefficients};
pub use render::{render, render_columns, render_columns_from};
