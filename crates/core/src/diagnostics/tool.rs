//! Unified diagnostic [`Tool`] enum dispatching scan, skip-check, and subset repair operations.

use std::io;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{Found, Region, Subset, declick, declip, repair_regions};
use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, Crossfades, EditError};

/// A diagnostic tool with its settings: scan, then repair any chosen subset of what it found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tool {
    DeClip(declip::Params),
    DeClick(declick::Params),
}

impl Tool {
    /// The tool's name, also the label of its undo step.
    pub fn label(&self) -> &'static str {
        match self {
            Tool::DeClip(_) => declip::LABEL,
            Tool::DeClick(_) => declick::LABEL,
        }
    }

    /// Find the regions of `channels` within `range` (empty: the whole file).
    pub fn scan(&self, doc: &DocState, range: Range<u64>, channels: ChannelMask, cancel: &AtomicBool) -> Result<Found, EditError> {
        Ok(match self {
            Tool::DeClip(p) => {
                let s = declip::scan(doc, range, channels, p, cancel)?;
                Found { regions: s.regions, truncated: s.truncated }
            }
            Tool::DeClick(p) => {
                let s = declick::scan(doc, range, channels, p, cancel)?;
                Found { regions: s.regions, truncated: s.truncated }
            }
        })
    }

    /// For each region, whether a repair would leave it alone.
    pub fn skipped(&self, doc: &DocState, regions: &[Region], cancel: &AtomicBool) -> Result<Vec<bool>, EditError> {
        let mut out = Vec::with_capacity(regions.len());
        for r in regions {
            if cancel.load(Ordering::Relaxed) {
                return Err(EditError::Cancelled);
            }
            out.push(self.fit(doc, r)?.is_none());
        }
        Ok(out)
    }

    /// Redraw only `regions` (as found by a scan of this document), as one edit labelled with
    /// the tool's name. Nothing outside them changes.
    pub fn repair(&self, doc: &DocState, regions: &[Region], xf: Crossfades, cancel: &AtomicBool) -> Result<Subset, EditError> {
        repair_regions(doc, regions, self.label(), xf, cancel, |d, r| self.fit(d, r))
    }

    /// Fits replacement samples for region `r` using this tool's interpolation model.
    fn fit(&self, doc: &DocState, r: &Region) -> io::Result<Option<Vec<f32>>> {
        match self {
            Tool::DeClip(_) => declip::fit(doc, r),
            Tool::DeClick(_) => declick::fit(doc, r),
        }
    }
}
