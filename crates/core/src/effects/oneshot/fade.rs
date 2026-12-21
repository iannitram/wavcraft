//! Fade In and Fade Out one-shot effects and curve definitions.

use std::ops::Range;

use soundcraft_dsp::offline::FadeShape;

use super::never;
use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, Crossfades, Edit, EditError, replace_range};

/// The curve of a fade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    /// Raised cosine (an S-curve): gentle at both ends.
    RaisedCosine,
}

impl FadeCurve {
    /// Maps this curve to the corresponding `soundcraft-dsp` fade shape.
    fn shape(self) -> FadeShape {
        match self {
            FadeCurve::Linear => FadeShape::Linear,
            FadeCurve::RaisedCosine => FadeShape::SCurve,
        }
    }

    /// The human-readable name of this fade curve.
    pub fn name(self) -> &'static str {
        match self {
            FadeCurve::Linear => "Linear",
            FadeCurve::RaisedCosine => "Raised Cosine",
        }
    }
}

/// Which end of the selection a fade works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeDir {
    In,
    Out,
}

/// The label a fade gets in the history: "Fade In (Linear)".
pub fn fade_label(dir: FadeDir, curve: FadeCurve) -> String {
    format!("Fade {} ({})", if dir == FadeDir::In { "In" } else { "Out" }, curve.name())
}

/// Fade the whole selection in (from silence to unity) or out (to silence) along `curve`.
pub fn fade(doc: &DocState, range: Range<u64>, channels: ChannelMask, dir: FadeDir, curve: FadeCurve, xf: Crossfades) -> Result<Edit, EditError> {
    let (start, n) = (range.start, (range.end - range.start).max(1));
    let shape = curve.shape();
    replace_range(doc, range, channels, &fade_label(dir, curve), xf, &never(), |at, ins, outs| {
        for (i, o) in ins.iter().zip(outs.iter_mut()) {
            for (k, (s, d)) in i.iter().zip(o.iter_mut()).enumerate() {
                let pos = at - start + k as u64;
                let t = match dir {
                    FadeDir::In => pos as f32 / n as f32,
                    FadeDir::Out => (n - 1 - pos) as f32 / n as f32,
                };
                *d = *s * shape.gain(t);
            }
        }
        Ok(())
    })
}
