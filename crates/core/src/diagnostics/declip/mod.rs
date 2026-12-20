//! DeClipper (B045): find the stretches where a signal was flattened against full scale, and
//! redraw each one as a smooth curve through the good samples either side.
//!
//! [`scan`] reads a range 64 K frames at a time and reports a [`Region`](super::Region) for every
//! run of at least [`Params::min_run`] consecutive samples of one sign whose size is at or above
//! the threshold level. [`declip`] scans, fits a cubic (least squares over up to [`FIT_SIDE`]
//! samples each side) to every run, and writes the result through one
//! [`replace_range`](crate::doc::edit::replace_range) from the first run to the last, so the
//! whole repair is one undo step named "DeClipper". Samples outside the runs are copied
//! through untouched.
//!
//! Limits: at most [`MAX_REGIONS`] runs are held; a scan that meets more stops there and sets
//! [`Scan::truncated`] (the first runs in frame order are repaired; run it again for the
//! rest). A run longer than [`MAX_REPAIR_RUN`] frames is a held level, not a clipped peak: it
//! is reported by [`scan`] but left alone by [`declip`] (counted in [`Repair::skipped`], as is
//! a run with fewer than two good samples on a side, at a file edge). There is no gain-reduce
//! option: a repaired peak may exceed full scale (up to [`PEAK_LIMIT`]) and the owner can
//! apply Gain afterwards.

mod params;
mod repair;
mod scan;

pub use params::{FIT_SIDE, LABEL, MAX_REGIONS, MAX_REPAIR_RUN, PEAK_LIMIT, Params, Repair, Scan};
pub use repair::declip;
pub(crate) use repair::fit;
pub use scan::scan;
