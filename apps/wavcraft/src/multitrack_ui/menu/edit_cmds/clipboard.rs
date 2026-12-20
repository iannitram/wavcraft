//! Clipboard, ripple-delete, trim, z-order, and nudge edit commands.

use wavcraft_core::multitrack::soundcraft_model::{ClipId, TrackId};

use super::mt_err;
use crate::multitrack_ui::MtView;
use crate::multitrack_ui::menu::types::{MtCmd, RippleScope, soundcraft_range};

impl MtView {
    /// Execute clipboard, ripple-delete, trim, z-order, and nudge clip commands.
    pub(super) fn run_clipboard_and_trim_cmd(
        &mut self,
        cmd: MtCmd,
        sel: &[ClipId],
        focus: Option<ClipId>,
        track: Option<TrackId>,
        sel_range: Option<(i64, i64)>,
    ) -> Result<Option<MtCmd>, String> {
        let Some(mt) = self.mt.as_mut() else { return Err("no session is open".into()) };
        let ph = mt.session.edit.playhead;
        let rate = mt.session.sample_rate;
        match cmd {
            MtCmd::EditSource => {
                if let Some(c) = focus
                    && let Some(t) = mt.clip_track(c)
                    && let Some(i) = mt.session.track(t).and_then(|tr| tr.clips().iter().position(|x| x.id == c))
                {
                    self.edit_request = Some((t, i + 1));
                }
            }
            MtCmd::Copy => self.clipboard = mt.copy_clips(sel),
            MtCmd::Cut => {
                self.clipboard = mt.copy_clips(sel);
                for c in sel {
                    mt.delete_clip(*c).map_err(mt_err)?;
                }
                self.select_clips(Vec::new());
            }
            MtCmd::Delete => {
                for c in sel {
                    mt.delete_clip(*c).map_err(mt_err)?;
                }
                self.select_clips(Vec::new());
            }
            MtCmd::Paste => {
                let Some(to) = self.target_track() else { return Err("add an audio track to paste onto".into()) };
                let Some(mt) = self.mt.as_mut() else { return Ok(None) };
                let made = mt.paste_clips(&self.clipboard, to, ph).map_err(mt_err)?;
                mt.bring_clips_to_front(&made);
                self.select_clips(made);
            }
            MtCmd::RippleClips => {
                mt.ripple_delete_clips(sel);
                self.select_clips(Vec::new());
            }
            MtCmd::RippleTime(scope) => {
                let Some((a, b)) = sel_range else { return Err("make a time selection first".into()) };
                let (tracks, only): (Vec<_>, Option<&[ClipId]>) = match scope {
                    RippleScope::SelectedClips => (sel.iter().filter_map(|c| mt.clip_track(*c)).collect(), Some(sel)),
                    RippleScope::AllTracks => (mt.session.tracks.iter().map(|t| t.id).collect(), None),
                    RippleScope::SelectedTrack => (track.into_iter().collect(), None),
                };
                mt.ripple_delete_time(&tracks, a, b, only).map_err(mt_err)?;
                mt.session.edit.selection = soundcraft_range(a, a);
                self.select_clips(Vec::new());
            }
            MtCmd::TrimToSelection | MtCmd::TrimInToPlayhead | MtCmd::TrimOutToPlayhead => {
                let Some(c) = focus else { return Ok(None) };
                let Some(clip) = mt.session.find_clip_mut(c) else { return Ok(None) };
                match cmd {
                    MtCmd::TrimToSelection => {
                        if let Some((a, b)) = sel_range {
                            if a > clip.start && a < clip.end() {
                                clip.trim_start_to(a);
                            }
                            if b > clip.start && b < clip.end() {
                                clip.trim_end_to(b);
                            }
                        }
                    }
                    MtCmd::TrimInToPlayhead => clip.trim_start_to(ph),
                    _ => clip.trim_end_to(ph),
                }
            }
            MtCmd::BringToFront => {
                mt.bring_clips_to_front(sel);
            }
            MtCmd::SendToBack => {
                mt.send_clips_to_back(sel);
            }
            MtCmd::NudgeLeft | MtCmd::NudgeRight => {
                let step = ((f64::from(rate.hz()) * 0.05).round() as i64).max(1);
                let delta = if cmd == MtCmd::NudgeRight { step } else { -step };
                let all: Vec<ClipId> = if self.suspend_groups {
                    sel.to_vec()
                } else {
                    let mut ids: Vec<ClipId> = sel.iter().flat_map(|c| mt.group_members(*c)).collect();
                    ids.sort_by_key(|c| c.0);
                    ids.dedup();
                    ids
                };
                mt.nudge_clips(&all, delta);
            }
            other => return Ok(Some(other)),
        }
        Ok(None)
    }
}
