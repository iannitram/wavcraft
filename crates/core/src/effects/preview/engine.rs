//! [`Preview`] state construction, parameter updates, bypass control, and run context setup.

use std::io;
use std::ops::Range;

use crate::doc::DocState;
use crate::doc::edit::ChannelMask;
use crate::effects::{Effect, Run, RunContext, validate};

/// Read-only looping preview runner for a selected document range and effect.
pub struct Preview<'a> {
    pub(super) effect: &'a dyn Effect,
    pub(super) doc: &'a DocState,
    pub(super) params: Vec<f64>,
    /// The selection to loop, normalized in [`Preview::new`] (never empty).
    pub(super) range: Range<u64>,
    /// The document channels the effect sees, in the order of the [`RunContext`].
    pub(super) active: Vec<usize>,
    /// The stateful run of the current loop pass, when the effect began one.
    pub(super) run: Option<Box<dyn Run>>,
    /// The next frame to read, always inside `range`.
    pub(super) cursor: u64,
    /// The dialog's power button is off: the selection plays dry (the effect's run still turns
    /// over, so switching back is seamless).
    pub(super) bypass: bool,
}

impl<'a> Preview<'a> {
    /// Validate `params` and `range` (in frames) and initialize a looping preview over `doc`.
    pub fn new(effect: &'a dyn Effect, params: Vec<f64>, doc: &'a DocState, range: Range<u64>, channels: ChannelMask) -> io::Result<Self> {
        validate(effect, &params).map_err(|why| io::Error::new(io::ErrorKind::InvalidInput, why))?;
        let len = doc.len_frames();
        if len == 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "no source frames to preview"));
        }
        let range = if range.start == range.end { 0..len } else { range };
        if range.start > range.end || range.end > len {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "selection outside the document"));
        }
        let active = channels.active(doc.channel_count());
        let cursor = range.start;
        let mut preview = Preview { effect, doc, params, range, active, run: None, cursor, bypass: false };
        preview.begin_run()?;
        Ok(preview)
    }

    /// Validate before replacing settings; the next render uses them at the current position.
    pub fn set_params(&mut self, params: Vec<f64>) -> io::Result<()> {
        validate(self.effect, &params).map_err(|why| io::Error::new(io::ErrorKind::InvalidInput, why))?;
        let run = self.effect.begin(&params, &self.context())?;
        self.params = params;
        self.run = run;
        Ok(())
    }

    /// The effect dialog's power button: off plays the selection dry.
    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    /// The run context for a fresh loop pass.
    pub(super) fn context(&self) -> RunContext<'_> {
        RunContext { doc: self.doc, range: self.range.clone(), channels: self.active.clone(), sample_rate: self.doc.sample_rate() }
    }

    /// Start the effect's run afresh for the next pass over the selection.
    pub(super) fn begin_run(&mut self) -> io::Result<()> {
        self.run = self.effect.begin(&self.params, &self.context())?;
        Ok(())
    }
}
