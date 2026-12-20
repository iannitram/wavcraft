//! Structural clip commands: split, merge, unique copy, silence selection, loop, lock, and mute.

use wavcraft_core::multitrack::soundcraft_model::ClipId;

use super::mt_err;
use crate::multitrack_ui::MtView;
use crate::multitrack_ui::menu::types::MtCmd;

impl MtView {
    /// Execute split, merge, unique copy, silence selection, loop, lock, and mute clip commands.
    pub(super) fn run_clip_struct_cmd(
        &mut self,
        cmd: MtCmd,
        sel: &[ClipId],
        focus: Option<ClipId>,
        sel_range: Option<(i64, i64)>,
    ) -> Result<Option<MtCmd>, String> {
        let Some(mt) = self.mt.as_mut() else { return Err("no session is open".into()) };
        let ph = mt.session.edit.playhead;
        match cmd {
            MtCmd::Split => {
                if let Some(c) = focus
                    && let Some(t) = mt.clip_track(c)
                {
                    mt.split_clip(t, c, ph).map_err(mt_err)?;
                }
            }
            MtCmd::SplitAll => {
                mt.split_all_at(ph);
            }
            MtCmd::MergeClips => {
                let made = mt.merge_clips(sel).map_err(mt_err)?;
                self.select_clips(made);
            }
            MtCmd::ConvertToUnique => {
                let targets: Vec<ClipId> = if sel.is_empty() { focus.into_iter().collect() } else { sel.to_vec() };
                for c in targets {
                    mt.convert_clip_to_unique(c).map_err(mt_err)?;
                }
            }
            MtCmd::SilenceSelection => {
                let Some((a, b)) = sel_range else { return Err("make a time selection first".into()) };
                mt.silence_selection_in_clips(sel, a, b).map_err(mt_err)?;
                self.sel_clips.retain(|c| mt.clip(*c).is_some());
                if self.sel_clip.is_some_and(|(_, c)| mt.clip(c).is_none()) {
                    self.sel_clip = self.sel_clips.first().and_then(|c| Some((mt.clip_track(*c)?, *c)));
                }
            }
            MtCmd::LockInTime | MtCmd::Mute => {
                let on = focus.and_then(|c| mt.clip(c)).is_some_and(|c| if cmd == MtCmd::Mute { c.muted } else { c.time_locked });
                for c in sel {
                    if let Some(clip) = mt.session.find_clip_mut(*c) {
                        if cmd == MtCmd::Mute {
                            clip.muted = !on;
                        } else {
                            clip.time_locked = !on;
                        }
                    }
                }
            }
            MtCmd::ToggleLoop => {
                let targets: Vec<ClipId> = if sel.is_empty() { focus.into_iter().collect() } else { sel.to_vec() };
                for c in targets {
                    mt.toggle_clip_loop(c).map_err(mt_err)?;
                }
            }
            other => return Ok(Some(other)),
        }
        Ok(None)
    }
}
