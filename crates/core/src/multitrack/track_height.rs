//! Track height presets (roadmap C106). A multitrack track is drawn at one of a few heights
//! (micro, mini, small, medium, large, jumbo, extreme). SoundCraft's model already has the
//! `TrackHeight` type, its sizes in points and the `Track::height` field, so none of that is
//! rebuilt here. What is added, in core only, is the way to read and change a track's height by
//! track id: set an exact height, set one by its name, or step one preset taller or shorter.
//!
//! A new track is `Medium` (88 points). Stepping stops at `Micro` and `Extreme`. A custom height
//! is kept as given and drawn clamped to 16 to 440 points. A name is one of the seven preset
//! names (any case, spaces around it ignored); "custom" and "fit to window" are not names here.
//!
//! Every call that fails changes nothing. Setting returns the old height; stepping returns the
//! new height. Drawing the rows is not here.

use soundcraft_model::{TrackHeight, TrackId};

use super::{MtError, Multitrack, err};

impl Multitrack {
    /// A track's height.
    pub fn track_height(&self, id: TrackId) -> Result<TrackHeight, MtError> {
        match self.session.track(id) {
            Some(t) => Ok(t.height),
            None => err("no such track"),
        }
    }

    /// A track's height in points, as the model draws it (custom heights clamped to 16 to 440).
    pub fn track_height_points(&self, id: TrackId) -> Result<f32, MtError> {
        Ok(self.track_height(id)?.points())
    }

    /// Set a track's height; returns the height it had. An unknown track is an error.
    pub fn set_track_height(&mut self, id: TrackId, height: TrackHeight) -> Result<TrackHeight, MtError> {
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        Ok(std::mem::replace(&mut t.height, height))
    }

    /// Set a track's height from a preset name; returns the height it had. An unknown name or an
    /// unknown track is an error and changes nothing.
    pub fn set_track_height_named(&mut self, id: TrackId, name: &str) -> Result<TrackHeight, MtError> {
        let Some(height) = TrackHeight::from_id(name.trim()) else {
            return err(format!("a track height is one of micro, mini, small, medium, large, jumbo, extreme, not {name:?}"));
        };
        self.set_track_height(id, height)
    }

    /// Move a track's height to the next preset taller (`taller` true) or shorter; returns the
    /// new height. At the largest or smallest preset it stays. An unknown track is an error.
    pub fn step_track_height(&mut self, id: TrackId, taller: bool) -> Result<TrackHeight, MtError> {
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        t.height = t.height.step(taller);
        Ok(t.height)
    }
}

#[cfg(test)]
mod tests;
