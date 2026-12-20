//! Multitrack recording helpers (arm state, overdub start/stop, and take placement results).

use wavcraft_core::mtrecord::{FAKE_CHANNELS, Recorder};
use wavcraft_core::multitrack::soundcraft_model::TrackId;
use wavcraft_core::multitrack::{MtError, Multitrack};

use super::player::Transport;

pub(in super::super) fn t_armed(mt: &Multitrack, id: TrackId) -> bool {
    mt.session.track(id).is_some_and(|t| t.mixer.record_arm)
}

/// Start recording the armed tracks at `at` seconds, with the session playing from there when
/// it has anything to play (overdub, C038).
pub(in super::super) fn start_recording(
    rec: &mut Option<Recorder>,
    mt: &Multitrack,
    transport: &mut Transport,
    dir: &std::path::Path,
    at: f64,
) -> Result<(), MtError> {
    if rec.is_some() {
        return Err(MtError("already recording".into()));
    }
    let start = mt.session.sample_rate.samples(at);
    let plans = mt.plan_takes(dir, FAKE_CHANNELS);
    let mut r = Recorder::start(plans, mt.rate(), start)?;
    r.punch = mt.punch.active();
    if mt.session.content_end() > start {
        transport.play(mt, start);
    }
    *rec = Some(r);
    Ok(())
}

/// Stop recording and place every take whose file holds audio. A track that failed does not
/// stop the others: returns how many were placed and one message per problem.
pub(in super::super) fn stop_recording(
    rec: &mut Option<Recorder>,
    mt: &mut Multitrack,
    transport: &mut Transport,
) -> Result<(usize, Vec<String>), MtError> {
    let r = rec.take().ok_or_else(|| MtError("not recording".into()))?;
    let (start, punch) = (r.start, r.punch);
    transport.stop();
    let report = r.stop()?;
    let mut failures = report.failures;
    let mut placed = 0;
    for w in report.written.into_iter().filter(|w| w.frames > 0) {
        match mt.place_take_in(w.track, start, &w.path, punch) {
            Ok(_) => placed += 1,
            Err(e) => failures.push(format!("{e} (the file is kept)")),
        }
    }
    Ok((placed, failures))
}

/// The message for a stop: `Ok` when nothing went wrong, else every problem and the count placed.
pub(in super::super) fn stop_result(placed: usize, failures: &[String]) -> Result<usize, MtError> {
    if failures.is_empty() { Ok(placed) } else { Err(MtError(format!("placed {placed} take(s); problems: {}", failures.join("; ")))) }
}
