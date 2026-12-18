//! Editing operations for per-track automation lanes: add, move, delete, and thin points.

use soundcraft_model::{AutoParam, TrackId};

use super::{MtError, Multitrack, err};

fn check_value(v: f32) -> Result<(), MtError> {
    if v.is_finite() { Ok(()) } else { err("a point's value must be a number") }
}

impl Multitrack {
    fn samples_at(&self, seconds: f64) -> Result<i64, MtError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return err("a time is a number of seconds, 0 or more");
        }
        let s = (seconds * f64::from(self.rate())).round();
        if s > soundcraft_model::time::MAX_POSITION as f64 {
            return err("that time is past the end of what a session can hold");
        }
        Ok(s as i64)
    }

    /// Add a point (or replace the one at that time). The value is clamped to the parameter's
    /// range. Returns the point's index.
    pub fn automation_add(&mut self, track: TrackId, param: &AutoParam, seconds: f64, value: f32) -> Result<usize, MtError> {
        check_value(value)?;
        let at = self.samples_at(seconds)?;
        let Some(t) = self.session.track_mut(track) else { return err("no such track") };
        let lane = t.lane_mut(param);
        lane.set_point(at, value);
        Ok(lane.points.iter().position(|p| p.at == at).unwrap_or(0))
    }

    /// Move point `index` to a new time and value. A point already at the new time is replaced.
    /// Returns the point's new index.
    pub fn automation_move(&mut self, track: TrackId, param: &AutoParam, index: usize, seconds: f64, value: f32) -> Result<usize, MtError> {
        check_value(value)?;
        let at = self.samples_at(seconds)?;
        let Some(t) = self.session.track_mut(track) else { return err("no such track") };
        let Some(lane) = t.automation.iter_mut().find(|l| &l.param == param) else { return err(format!("no {} lane yet", param.label())) };
        if index >= lane.points.len() {
            return err(format!("no point {index}: the lane has {}", lane.points.len()));
        }
        lane.points.remove(index);
        lane.set_point(at, value);
        Ok(lane.points.iter().position(|p| p.at == at).unwrap_or(0))
    }

    /// Delete point `index`.
    pub fn automation_delete(&mut self, track: TrackId, param: &AutoParam, index: usize) -> Result<(), MtError> {
        let Some(t) = self.session.track_mut(track) else { return err("no such track") };
        let Some(lane) = t.automation.iter_mut().find(|l| &l.param == param) else { return err(format!("no {} lane yet", param.label())) };
        if index >= lane.points.len() {
            return err(format!("no point {index}: the lane has {}", lane.points.len()));
        }
        lane.points.remove(index);
        Ok(())
    }

    /// Thin the lane: remove points whose removal changes the curve by less than `tolerance` (in
    /// the parameter's own unit: dB for volume, pan units for pan). Returns how many were removed.
    pub fn automation_thin(&mut self, track: TrackId, param: &AutoParam, tolerance: f32) -> Result<usize, MtError> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return err("a tolerance is a number, 0 or more");
        }
        let Some(t) = self.session.track_mut(track) else { return err("no such track") };
        let Some(lane) = t.automation.iter_mut().find(|l| &l.param == param) else { return err(format!("no {} lane yet", param.label())) };
        Ok(lane.thin(tolerance))
    }
}
