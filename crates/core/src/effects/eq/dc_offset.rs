//! DC Offset removal effect: measures each channel's mean over the selection and subtracts it.

use std::io;

use super::super::{Effect, Run, RunContext};

/// DC Offset removal: subtracts each channel's mean over the processed range.
pub struct DcOffset;

struct Subtract(Vec<f32>);

impl Run for Subtract {
    /// Subtract each channel's pre-measured DC mean from every sample in the chunk.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        for ((i, o), m) in input.iter().zip(output.iter_mut()).zip(&self.0) {
            for (a, b) in i.iter().zip(o.iter_mut()) {
                *b = *a - m;
            }
        }
        Ok(())
    }
}

impl Effect for DcOffset {
    /// Return the stable effect identifier (`"dc_offset"`).
    fn id(&self) -> &'static str {
        "dc_offset"
    }
    /// Return the display name (`"Remove DC Offset"`).
    fn name(&self) -> &'static str {
        "Remove DC Offset"
    }
    /// Measure each channel's mean over the selection in streaming blocks and return a subtraction run.
    fn begin(&self, _params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        // One streaming pass to measure the means (64 K frames at a time, never the whole file).
        let mut buf = vec![0.0f32; crate::store::BLOCK_FRAMES];
        let mut means = Vec::with_capacity(ctx.channels.len());
        for &c in &ctx.channels {
            let (mut sum, mut at) = (0.0f64, ctx.range.start);
            while at < ctx.range.end {
                let m = (ctx.range.end - at).min(buf.len() as u64) as usize;
                let got = ctx.doc.read(c, at, &mut buf[..m])?;
                if got != m {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length"));
                }
                sum += buf[..m].iter().filter(|v| v.is_finite()).map(|&v| f64::from(v)).sum::<f64>();
                at += m as u64;
            }
            means.push((sum / ctx.range.end.saturating_sub(ctx.range.start).max(1) as f64) as f32);
        }
        Ok(Some(Box::new(Subtract(means))))
    }
    /// Reject stateless processing because DC offset removal requires a full-range mean pass first.
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "Remove DC Offset measures the range first: run it through effects::apply"))
    }
}
