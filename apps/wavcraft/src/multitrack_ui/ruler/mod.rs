//! Overview navigator, wheel handling, slim action strip, time ruler, horizontal scrollbar, and snap helpers.

mod action_strip;
mod navigator;
mod snap;
mod time_ruler;
mod wheel;

pub(super) use snap::{collect_snap_targets, ruler_step, snap_sample};
