//! Which blocks of a spectrogram `Overview` an edit makes stale (roadmap B147). Pure integer
//! arithmetic; it mirrors the grid in `spectrogram.rs` (hop = FFT length / 2, 16 FFTs a block).

mod range;

#[cfg(test)]
mod oracle;
#[cfg(test)]
mod tests;

pub use range::dirty_blocks;
