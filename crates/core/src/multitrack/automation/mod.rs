//! Per-track automation (f109, roadmap C174 and C178): volume and pan lanes with editable points.
//! The lane, its points, the value range and the interpolation are SoundCraft's own
//! (`soundcraft_model::AutomationLane`); this module only adds the editing vocabulary the Multitrack
//! view and the control channel share: add, move, delete and thin, and the value at a time.
//! Playback and mixdown will follow the same lanes when they land.

use soundcraft_model::{AutoParam, AutomationLane, TrackId};

use super::{MtError, Multitrack, err};

mod edit;
mod state;
#[cfg(test)]
mod tests;

/// The parameters this alpha has lanes for.
pub const LANE_PARAMS: [AutoParam; 2] = [AutoParam::Volume, AutoParam::Pan(0)];

/// `volume` or `pan`; anything else is refused with the list.
pub fn parse_param(s: &str) -> Result<AutoParam, MtError> {
    match AutoParam::parse(s) {
        Some(p) if LANE_PARAMS.contains(&p) => Ok(p),
        _ => err(format!("automation lanes here are volume or pan, not {s:?}")),
    }
}

impl Multitrack {
    /// The lane of `param` on a track, if it has one yet.
    pub fn lane(&self, track: TrackId, param: &AutoParam) -> Option<&AutomationLane> {
        self.session.track(track)?.lane(param)
    }

    /// The value of the track's `param` at `seconds`: the lane's (linear between points, held at
    /// the ends), or the parameter's default when there is no lane or it has no points.
    pub fn automation_value_at(&self, track: TrackId, param: &AutoParam, seconds: f64) -> f32 {
        let default = param.range().2;
        let at = (seconds.max(0.0) * f64::from(self.rate())).round() as i64;
        self.lane(track, param).map_or(default, |l| l.value_at(at, default))
    }
}
