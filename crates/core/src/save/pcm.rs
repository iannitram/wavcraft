//! Block-streaming sample loop, PCM byte packing, quantization, and shared I/O error helpers.

use std::io::{self, Write};
use std::sync::atomic::Ordering;

use crate::dither::Ditherer;
use crate::doc::DocState;
use crate::store::BLOCK_FRAMES;

use super::api::Hooks;
use super::formats::{Part, SampleType};

/// The PCM samples of `part` in `ty`, written to `out` (`big`: big-endian).
pub(super) fn write_pcm(
    out: &mut impl Write,
    doc: &DocState,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
    big: bool,
) -> io::Result<()> {
    let mut xf = hooks.transform.map(|c| c.borrow_mut());
    let out_channels = xf.as_ref().map_or(part.channels.len(), |t| t.channels);
    let mut tbufs = vec![vec![0f32; BLOCK_FRAMES]; if xf.is_some() { out_channels } else { 0 }];
    let mut bytes = Vec::with_capacity(BLOCK_FRAMES * out_channels * ty.bytes());
    // A163: one quantiser per written channel for the whole file, so its noise and filter state
    // carry across blocks. With the document's dither off it is plain [`quantize`].
    let mut dithers: Vec<Ditherer> = (0..out_channels).map(|ch| Ditherer::new(&hooks.dither.unwrap_or(doc.source().dither), ch)).collect();
    stream_samples(doc, part, progress, hooks, |bufs, n| {
        let bufs: &[Vec<f32>] = match xf.as_mut() {
            Some(t) => {
                (t.apply)(bufs, n, &mut tbufs)?;
                &tbufs
            }
            None => bufs,
        };
        bytes.clear();
        for i in 0..n {
            for (buf, dither) in bufs.iter().zip(dithers.iter_mut()) {
                push_sample(&mut bytes, buf[i], ty, big, dither);
            }
        }
        out.write_all(&bytes)
    })
}

/// Read `part` 64 K frames at a time and hand each block to `emit` with the number of frames
/// filled. The one sample loop: progress and the test failure point live here, for every format.
pub(super) fn stream_samples(
    doc: &DocState,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
    mut emit: impl FnMut(&[Vec<f32>], usize) -> io::Result<()>,
) -> io::Result<()> {
    let frames = part.frames.end - part.frames.start;
    let mut bufs = vec![vec![0f32; BLOCK_FRAMES]; part.channels.len()];
    let mut at = 0u64;
    while at < frames {
        if cancelled(hooks) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let n = (frames - at).min(BLOCK_FRAMES as u64) as usize;
        for (&ch, buf) in part.channels.iter().zip(bufs.iter_mut()) {
            let got = doc.read(ch, part.frames.start + at, &mut buf[..n])?;
            if got != n {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("channel {ch} gave {got} of {n} frames at {at}")));
            }
        }
        emit(&bufs, n)?;
        at += n as u64;
        if hooks.fail_after.is_some_and(|f| at >= f && at < frames) {
            return Err(io::Error::other("test: the disk went away"));
        }
        progress(at as f64 / frames as f64);
        if !hooks.block_delay.is_zero() {
            std::thread::sleep(hooks.block_delay);
        }
    }
    if cancelled(hooks) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
    }
    Ok(())
}

/// Whether the save has been asked to stop (A263).
pub(super) fn cancelled(hooks: Hooks) -> bool {
    hooks.cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

/// One sample as bytes: little-endian unless `big`.
fn push_sample(bytes: &mut Vec<u8>, x: f32, ty: SampleType, big: bool, dither: &mut Ditherer) {
    let mut quantize = |x: f32, bits: u32| dither.quantize(x, bits);
    match (ty, big) {
        (SampleType::Int16, false) => bytes.extend_from_slice(&(quantize(x, 16) as i16).to_le_bytes()),
        (SampleType::Int16, true) => bytes.extend_from_slice(&(quantize(x, 16) as i16).to_be_bytes()),
        (SampleType::Int24, false) => bytes.extend_from_slice(&quantize(x, 24).to_le_bytes()[..3]),
        (SampleType::Int24, true) => bytes.extend_from_slice(&quantize(x, 24).to_be_bytes()[1..]),
        (SampleType::Int32, false) => bytes.extend_from_slice(&quantize(x, 32).to_le_bytes()),
        (SampleType::Int32, true) => bytes.extend_from_slice(&quantize(x, 32).to_be_bytes()),
        (SampleType::Float32, false) => bytes.extend_from_slice(&x.to_le_bytes()),
        (SampleType::Float32, true) => bytes.extend_from_slice(&x.to_be_bytes()),
        (SampleType::Float64, false) => bytes.extend_from_slice(&f64::from(x).to_le_bytes()),
        (SampleType::Float64, true) => bytes.extend_from_slice(&f64::from(x).to_be_bytes()),
    }
}

/// `x` (full scale ±1) as a `bits`-bit integer, rounded and clamped; NaN is 0.
/// Returns `0` when `bits` is outside `1..=32`.
pub fn quantize(x: f32, bits: u32) -> i32 {
    if !(1..=32).contains(&bits) {
        return 0;
    }
    let scale = (1u64 << (bits - 1)) as f64;
    let x = if x.is_nan() { 0.0 } else { f64::from(x) };
    (x * scale).round().clamp(-scale, scale - 1.0) as i32
}

pub(super) fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantize_guards_out_of_range_bits_and_non_finite_samples() {
        assert_eq!(quantize(0.5, 0), 0);
        assert_eq!(quantize(0.5, 33), 0);
        assert_eq!(quantize(0.5, 65), 0);
        assert_eq!(quantize(f32::NAN, 16), 0);
        assert_eq!(quantize(f32::INFINITY, 16), 32_767);
        assert_eq!(quantize(f32::NEG_INFINITY, 16), -32_768);
        assert_eq!(quantize(1.0, 32), i32::MAX);
        assert_eq!(quantize(-1.0, 32), i32::MIN);
    }
}
