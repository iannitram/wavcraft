//! RMS settings (roadmap A315, core part): the sine / square reference offset, the account-for-DC
//! option and the window width, on exact hand-computed signals. Expected numbers:
//! - a full-scale square wave has RMS 1, a full-scale sine 1/sqrt(2), so the sine reference
//!   offset is 20 * log10(sqrt(2)) = 3.010299956639812 dB;
//! - [0.75, 0.25] repeated has mean 0.5 and mean square 0.3125: RMS sqrt(0.3125) =
//!   0.5590169943749475, and 0.25 once the mean is removed (0.3125 - 0.25 = 0.0625).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::stats::{self, ChannelScan, ChannelStats, RmsReference, RmsSettings};
use wavcraft_core::store::{Store, StoreOptions};

#[path = "rms_settings/reference_and_dc.rs"]
mod reference_and_dc;
#[path = "rms_settings/scan_with.rs"]
mod scan_with;

const RATE: u32 = 48_000;
const SINE_DB: f64 = 3.010299956639812;

/// Scans `data` with the given window, chunk size, and DC-removal flag.
fn run(data: &[f32], window: u64, chunk: usize, dc: bool) -> ChannelStats {
    let mut s = ChannelScan::new(0, window).with_account_for_dc(dc);
    for c in data.chunks(chunk.max(1)) {
        s.add(c);
    }
    s.finish()
}

/// Returns whether two `f64` values agree within `1e-12`.
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}
