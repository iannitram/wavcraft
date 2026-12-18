use std::ops::Range;

use super::Plan;

/// Skip Selection plays this long before the skipped part, to hear the cut's lead-in.
pub const SKIP_PREROLL_SECS: f64 = 2.0;
/// ... and this long after it.
pub const SKIP_POSTROLL_SECS: f64 = 2.0;

/// What Play is asked to play.
#[derive(Debug, Clone)]
pub struct Request {
    pub selection: Range<usize>,
    pub cursor: usize,
    pub frames: usize,
    /// The part of the file on screen (for Loop with nothing selected).
    pub view: Range<f64>,
    pub rate: u32,
    pub looping: bool,
    pub skip_selection: bool,
    /// Frames to start before a selection and to carry on after it (0: off).
    pub preroll: usize,
    pub postroll: usize,
}

/// The plan for `req` and the frame to start at, or `None` when there is nothing to play.
///
/// - Skip Selection with a selection: from [`SKIP_PREROLL_SECS`] before it to
///   [`SKIP_POSTROLL_SECS`] after it, jumping over the selection;
/// - a selection: just the selection, or with pre/post-roll from `preroll` before it to
///   `postroll` after it;
/// - Loop with no selection: the view, from the cursor if it is in view;
/// - otherwise: from the cursor to the end of the file.
pub fn plan_for(req: &Request) -> Option<(Plan, f64)> {
    let frames = req.frames as f64;
    let rate = f64::from(req.rate.max(1));
    let (sel_a, sel_b) = (req.selection.start.min(req.frames) as f64, req.selection.end.min(req.frames) as f64);
    let has_sel = sel_b > sel_a;
    let (mut plan, from) = if has_sel && req.skip_selection {
        let start = (sel_a - SKIP_PREROLL_SECS * rate).max(0.0);
        let end = (sel_b + SKIP_POSTROLL_SECS * rate).min(frames);
        let mut p = Plan::new(start, end);
        p.skip_start = sel_a;
        p.skip_end = sel_b;
        (p, start)
    } else if has_sel {
        let start = (sel_a - req.preroll as f64).max(0.0);
        (Plan::new(start, (sel_b + req.postroll as f64).min(frames)), start)
    } else if req.looping {
        let (a, b) = (req.view.start.max(0.0), req.view.end.min(frames));
        let cursor = req.cursor as f64;
        (Plan::new(a, b), if cursor >= a && cursor < b { cursor } else { a })
    } else {
        let c = (req.cursor as f64).min(frames);
        (Plan::new(c, frames), c)
    };
    plan.looping = req.looping;
    (plan.period() > 0.0).then_some((plan, from))
}
