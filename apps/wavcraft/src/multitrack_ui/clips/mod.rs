//! Clip waveform peak cache, clip rendering, edge trimming, marquee selection, and clip drag/tool handlers.

mod drag;
mod lane;
mod paint;
mod peaks;

pub(super) use lane::LaneClipCtx;
pub(super) use peaks::SourcePeaks;
