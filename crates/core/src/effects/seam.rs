//! Core effect traits (`Effect`, `Run`), `RunContext`, and the offline `apply` driver.

use std::io;
use std::ops::Range;
use std::sync::atomic::AtomicBool;

use crate::doc::DocState;
use crate::doc::edit::{self, ChannelMask, Crossfades, Edit, EditError};

use super::{EffectStream, ParamDesc, validate};

/// Block size hint given to wrapped plugins (chunks are 64 K frames; plugins loop internally).
pub(crate) const CHUNK_HINT: usize = 4096;

/// A process over audio.
pub trait Effect: Sync {
    /// Stable lowercase key; the control channel calls the effect `effect.<id>`.
    fn id(&self) -> &'static str;
    /// The menu text and the undo step's name (`Invert`).
    fn name(&self) -> &'static str;
    /// The settings a dialog shows. Empty for an effect with none.
    fn parameters(&self) -> &'static [ParamDesc] {
        &[]
    }
    /// Start a run over `ctx`. An effect that needs memory between chunks (a filter), the sample
    /// rate or a measurement of the range (a mean) returns its [`Run`] here; then [`apply`]
    /// calls the run instead of [`Effect::process`]. The default is no run.
    fn begin(&self, _params: &[f64], _ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(None)
    }
    /// Process one chunk on its own (the stateless path, used when [`Effect::begin`] gives no run).
    /// `first_frame` is the chunk's first frame within the document; `input`
    /// and `output` hold one slice per active channel, all the same length. The output has the
    /// same length as the input (the effect seam is length-preserving).
    fn process(&self, params: &[f64], first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()>;
    /// A stateful block processor for live use and the rack (f31), or `Ok(None)` (the default) for
    /// an effect that needs no memory between blocks. `Err` says why this effect cannot stream
    /// with these settings, and the rack refuses it. Must allocate everything it needs here, not
    /// in `process_block`.
    fn stream(&self, _params: &[f64], _channels: usize, _rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(None)
    }
}

/// What a stateful effect is told when a run starts (see [`Effect::begin`]).
pub struct RunContext<'a> {
    /// The document being processed (its state before the edit).
    pub doc: &'a DocState,
    /// The frames to process.
    pub range: Range<u64>,
    /// The document channels being processed, in the order the chunks present them.
    pub channels: Vec<usize>,
    pub sample_rate: u32,
}

/// One run of a stateful effect: it sees the chunks of a range in order, so a filter can carry
/// its memory from one 64 K-frame chunk into the next (no click at the join).
pub trait Run {
    /// Same contract as [`Effect::process`]; `first_frame` is within the document.
    fn process(&mut self, first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()>;
}

/// Run `effect` over `range` of `doc` on `channels`, as one undoable edit named for the effect.
/// An empty `range` means the whole file. Streams through `replace_range`; `cancel` stops it
/// between chunks ([`EditError::Cancelled`], nothing changed).
pub fn apply(
    effect: &dyn Effect,
    params: &[f64],
    doc: &DocState,
    range: Range<u64>,
    channels: ChannelMask,
    xf: Crossfades,
    cancel: &AtomicBool,
) -> Result<Edit, EditError> {
    validate(effect, params).map_err(|why| EditError::Io(io::Error::new(io::ErrorKind::InvalidInput, why)))?;
    let range = if range.start < range.end { range } else { 0..doc.len_frames() };
    let ctx = RunContext { doc, range: range.clone(), channels: channels.active(doc.channel_count()), sample_rate: doc.sample_rate() };
    let mut run = effect.begin(params, &ctx).map_err(EditError::Io)?;
    edit::replace_range(doc, range.clone(), channels, effect.name(), xf, cancel, |at, input, output| match run.as_mut() {
        Some(run) => run.process(at, input, output),
        None => effect.process(params, at, input, output),
    })
}
