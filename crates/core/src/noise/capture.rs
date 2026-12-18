//! Capturing a [`NoisePrint`] from a document selection via windowed STFT.

use std::ops::Range;

use rustfft::num_complex::Complex32;

use super::{NoisePrint, PRINT_FFT};
use crate::doc::DocState;
use crate::stft::Stft;

/// Learn the noise spectrum of `range` of `doc` on every channel: FFT frames of
/// [`PRINT_FFT`] at 50 % overlap, magnitudes averaged. Reads through the store a frame at a
/// time, so a long selection is never held in RAM. A selection shorter than one FFT frame
/// (about 85 ms at 48 kHz) is refused.
pub fn capture(doc: &DocState, range: Range<u64>) -> Result<NoisePrint, String> {
    let len = doc.len_frames();
    if range.start >= range.end || range.end > len {
        return Err("Select some noise first".to_string());
    }
    let n = PRINT_FFT as u64;
    if range.end - range.start < n {
        return Err(format!(
            "The noise selection is too short: at least {PRINT_FFT} frames are needed ({} ms)",
            1000 * n / u64::from(doc.sample_rate().max(1))
        ));
    }
    let stft = Stft::new(PRINT_FFT, 50)?;
    let energy = stft.window_energy().sqrt();
    let hop = stft.hop() as u64;
    let mut density = Vec::new();
    let mut frames = 0;
    let (mut scratch, mut spec) = (Vec::new(), vec![Complex32::new(0.0, 0.0); stft.bins()]);
    let mut buf = vec![0.0f32; PRINT_FFT];
    for c in 0..doc.channel_count() {
        let mut sum = vec![0.0f64; stft.bins()];
        frames = 0;
        let mut at = range.start;
        while at + n <= range.end {
            let got = doc.read(c, at, &mut buf).map_err(|e| e.to_string())?;
            if got != PRINT_FFT {
                return Err("The document is shorter than its length".to_string());
            }
            stft.analyse(&buf, at as i64, at as i64, &mut scratch, &mut spec);
            for (s, x) in sum.iter_mut().zip(&spec) {
                *s += f64::from(x.norm());
            }
            frames += 1;
            at += hop;
        }
        density.push(sum.iter().map(|s| (s / frames as f64) as f32 / energy).collect());
    }
    Ok(NoisePrint { sample_rate: doc.sample_rate(), density, frames })
}
