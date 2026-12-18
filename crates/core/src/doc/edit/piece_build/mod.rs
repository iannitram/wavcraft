//! Building channels, piece splicing, crossfades, and clip channel mapping.

mod channel;
mod clip;
mod splice;
mod state;

pub(super) use channel::{slice, zeros};
pub(super) use clip::paste_sources;
pub(super) use splice::{Seg, build};
pub(super) use state::{check_range, finish};
