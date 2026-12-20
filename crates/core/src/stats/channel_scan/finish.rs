//! Finalization and window/run-closing helpers for [`ChannelScan`].

use super::super::types::{ChannelStats, MAX_CLIP_RUNS_KEPT, MIN_CLIP_RUN, to_db};
use super::ChannelScan;

/// Records the open clipped run if it meets [`MIN_CLIP_RUN`] and resets its length.
pub(super) fn close_run(scan: &mut ChannelScan) {
    if scan.run_len >= MIN_CLIP_RUN {
        scan.runs += 1;
        scan.clipped += scan.run_len;
        if scan.starts.len() < MAX_CLIP_RUNS_KEPT {
            scan.starts.push(scan.run_start);
        }
    }
    scan.run_len = 0;
}

/// Computes RMS for the accumulated window samples and folds it into running window extrema.
pub(super) fn close_window(scan: &mut ChannelScan) {
    let n = scan.win_n as f64;
    let mean_sq = scan.win_sq / n;
    let rms = if scan.account_dc {
        let mean = scan.win_sum / n;
        (mean_sq - mean * mean).max(0.0).sqrt()
    } else {
        mean_sq.sqrt()
    };
    scan.windows += 1;
    scan.rms_sum += rms;
    scan.rms_min = scan.rms_min.min(rms);
    if rms > 0.0 {
        scan.rms_min_quiet = scan.rms_min_quiet.min(rms);
    }
    scan.rms_max = scan.rms_max.max(rms);
    scan.win_sq = 0.0;
    scan.win_sum = 0.0;
    scan.win_n = 0;
}

/// Finalizes `scan`, closing any open clip run and sole trailing RMS window, into [`ChannelStats`].
pub(super) fn finish_scan(mut scan: ChannelScan) -> ChannelStats {
    close_run(&mut scan);
    let n = scan.frames();
    // A trailing part-window counts only when it is all there is.
    if scan.windows == 0 && scan.win_n > 0 {
        close_window(&mut scan);
    }
    let have = n > 0;
    let bit_depth = if scan.fractional {
        32
    } else if scan.bits_or == 0 {
        0
    } else {
        24 - scan.bits_or.trailing_zeros()
    };
    ChannelStats {
        frames: n,
        peak: scan.peak,
        peak_frame: scan.peak_frame,
        min: if have { scan.min } else { 0.0 },
        min_frame: scan.min_frame,
        max: if have { scan.max } else { 0.0 },
        max_frame: scan.max_frame,
        dc_offset: if have { scan.sum / n as f64 } else { 0.0 },
        rms_min: if scan.windows > 0 { scan.rms_min } else { 0.0 },
        rms_max: scan.rms_max,
        rms_avg: if scan.windows > 0 { scan.rms_sum / scan.windows as f64 } else { 0.0 },
        rms_total: if have {
            if scan.account_dc {
                let nf = n as f64;
                let mean = scan.sum / nf;
                (scan.sum_sq / nf - mean * mean).max(0.0).sqrt()
            } else {
                (scan.sum_sq / n as f64).sqrt()
            }
        } else {
            0.0
        },
        windows: scan.windows,
        clipped_runs: scan.runs,
        clipped_samples: scan.clipped,
        clip_starts: scan.starts,
        bit_depth,
    }
}

/// Computes the dynamic range in dB between the loudest and quietest non-silent RMS windows.
pub(super) fn dynamic_range_db(scan: &ChannelScan) -> Option<f64> {
    (scan.rms_min_quiet.is_finite() && scan.rms_max > 0.0).then(|| to_db(scan.rms_max) - to_db(scan.rms_min_quiet))
}
