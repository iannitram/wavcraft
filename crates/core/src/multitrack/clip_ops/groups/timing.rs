//! Clip looping and real-time vari-speed stretch operations.

use super::super::super::{MtError, Multitrack, err};
use super::super::render_prep::{clip_loop_len_in, loop_len_key};
use soundcraft_model::ClipId;

impl Multitrack {
    /// Whether `clip` has Loop enabled.
    pub fn is_clip_looped(&self, clip: ClipId) -> bool {
        self.clip(clip).is_some_and(|c| c.loop_id.is_some())
    }

    /// Loop cycle length in samples for `clip` when looped.
    pub fn clip_loop_len(&self, clip: ClipId) -> Option<i64> {
        let c = self.clip(clip)?;
        clip_loop_len_in(&self.session, c)
    }

    /// Clip > Loop: toggle loop repeat on `clip`. When enabled, extending the clip's right edge
    /// repeats the cycle; when disabled, the clip clamps back to its cycle/source length.
    pub fn toggle_clip_loop(&mut self, clip: ClipId) -> Result<bool, MtError> {
        let Some(c) = self.clip(clip).cloned() else { return err("no such clip") };
        if !c.is_audio() {
            return err("only audio clips can loop");
        }
        if c.loop_id.is_some() {
            let cycle = clip_loop_len_in(&self.session, &c).unwrap_or(c.length);
            if let Some(cm) = self.session.find_clip_mut(clip) {
                cm.loop_id = None;
                cm.length = cm.length.min(cycle).max(1);
            }
            self.session.edit.values.remove(&loop_len_key(clip));
            Ok(false)
        } else {
            let cycle = c.length.max(1);
            self.session.edit.values.insert(loop_len_key(clip), cycle as f64);
            if let Some(cm) = self.session.find_clip_mut(clip) {
                cm.loop_id = Some(clip.0);
            }
            Ok(true)
        }
    }

    /// Stretch > Stretch Mode / Stretch Properties: set `clip`'s real-time vari-speed stretch
    /// ratio (1.0 = normal, 2.0 = twice as long / half speed, 0.5 = half as long / double speed),
    /// scaling `clip.length` proportionally.
    pub fn set_clip_stretch(&mut self, clip: ClipId, ratio: f64) -> Result<(), MtError> {
        if !ratio.is_finite() || !(0.25..=4.0).contains(&ratio) {
            return err("stretch ratio must be between 25% and 400%");
        }
        let Some(cm) = self.session.find_clip_mut(clip) else { return err("no such clip") };
        if !cm.is_audio() {
            return err("only audio clips can be stretched");
        }
        let old = if cm.stretch.is_finite() && cm.stretch > 0.0 { cm.stretch } else { 1.0 };
        let base_len = (cm.length as f64 / old).max(1.0);
        cm.stretch = ratio;
        cm.length = (base_len * ratio).round().max(1.0) as i64;
        Ok(())
    }
}
