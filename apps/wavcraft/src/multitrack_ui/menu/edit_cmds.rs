//! Clip-level edit, trim, split, merge, media, and property menu commands.

use wavcraft_core::multitrack::soundcraft_model::{ClipId, TrackId};

use super::super::{MtView, PropsForm};
use super::dialogs::{ClipColorForm, InlineGainForm, InlineRenameForm, MatchLoudnessForm, StretchPropsForm};
use super::types::{MtCmd, MtRequest, RippleScope, soundcraft_range};

impl MtView {
    /// Execute clip-editing and clip-property commands; returns `Ok(Some(cmd))` for session-level
    /// commands handled by [`Self::run_cmd_inner`].
    pub(super) fn try_run_edit_cmd(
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
        let e = |e: wavcraft_core::multitrack::MtError| e.to_string();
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
                    mt.delete_clip(*c).map_err(e)?;
                }
                self.select_clips(Vec::new());
            }
            MtCmd::Delete => {
                for c in sel {
                    mt.delete_clip(*c).map_err(e)?;
                }
                self.select_clips(Vec::new());
            }
            MtCmd::Paste => {
                let Some(to) = self.target_track() else { return Err("add an audio track to paste onto".into()) };
                let Some(mt) = self.mt.as_mut() else { return Ok(None) };
                let made = mt.paste_clips(&self.clipboard, to, ph).map_err(e)?;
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
                mt.ripple_delete_time(&tracks, a, b, only).map_err(e)?;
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
            MtCmd::Split => {
                if let Some(c) = focus
                    && let Some(t) = mt.clip_track(c)
                {
                    mt.split_clip(t, c, ph).map_err(e)?;
                }
            }
            MtCmd::SplitAll => {
                mt.split_all_at(ph);
            }
            MtCmd::MergeClips => {
                let made = mt.merge_clips(sel).map_err(e)?;
                self.select_clips(made);
            }
            MtCmd::ConvertToUnique => {
                let targets: Vec<ClipId> = if sel.is_empty() { focus.into_iter().collect() } else { sel.to_vec() };
                for c in targets {
                    mt.convert_clip_to_unique(c).map_err(e)?;
                }
            }
            MtCmd::SilenceSelection => {
                let Some((a, b)) = sel_range else { return Err("make a time selection first".into()) };
                mt.silence_selection_in_clips(sel, a, b).map_err(e)?;
                self.sel_clips.retain(|c| mt.clip(*c).is_some());
                if self.sel_clip.is_some_and(|(_, c)| mt.clip(c).is_none()) {
                    self.sel_clip = self.sel_clips.first().and_then(|c| Some((mt.clip_track(*c)?, *c)));
                }
            }
            MtCmd::MatchClipLoudness => {
                let targets: Vec<ClipId> = if sel.is_empty() { focus.into_iter().collect() } else { sel.to_vec() };
                if !targets.is_empty() {
                    self.match_loudness = Some(MatchLoudnessForm { clips: targets, target_lufs: -16.0 });
                }
            }
            MtCmd::InlineRename => {
                if let Some(c) = focus
                    && let Some(cl) = mt.clip(c)
                {
                    self.inline_rename = Some(InlineRenameForm { clip: c, name: cl.name.clone(), focus: true });
                }
            }
            MtCmd::InlineClipGain => {
                let targets: Vec<ClipId> = if sel.is_empty() { focus.into_iter().collect() } else { sel.to_vec() };
                if let Some(c) = focus
                    && let Some(cl) = mt.clip(c)
                {
                    self.inline_gain = Some(InlineGainForm { clips: targets, gain_db: cl.gain_db, checkpointed: false });
                }
            }
            MtCmd::OpenClipColor => {
                let all: Vec<ClipId> = sel.iter().flat_map(|c| mt.group_members(*c)).collect();
                let rgb = focus
                    .and_then(|c| {
                        let cl = mt.clip(c)?;
                        cl.color.or_else(|| mt.clip_track(c).and_then(|t| mt.session.track(t)).map(|t| t.color))
                    })
                    .unwrap_or([86, 132, 214]);
                self.clip_color = Some(ClipColorForm { clips: all, rgb });
            }
            MtCmd::ClipProperties => {
                if let Some(c) = focus
                    && let (Some(t), Some(cl)) = (mt.clip_track(c), mt.clip(c).cloned())
                {
                    let m = mt.clip_tempo(c);
                    let sr = f64::from(mt.rate().max(1));
                    self.props = Some(PropsForm {
                        track: t,
                        clip: c,
                        name: cl.name,
                        gain: cl.gain_db,
                        fade_in_ms: (cl.fade_in.len as f64 / sr * 1000.0) as f32,
                        fade_out_ms: (cl.fade_out.len as f64 / sr * 1000.0) as f32,
                        muted: cl.muted,
                        locked: cl.time_locked,
                        bpm: m.bpm.map(|b| b.to_string()).unwrap_or_default(),
                        beats: m.beats.map(|b| b.to_string()).unwrap_or_default(),
                        key: m.key.unwrap_or_default(),
                    });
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
                    mt.toggle_clip_loop(c).map_err(e)?;
                }
            }
            MtCmd::RevealInFiles => {
                if let Some(c) = focus
                    && let Some(cl) = mt.clip(c)
                    && let Some(src_id) = cl.source()
                {
                    let key = mt
                        .session
                        .sources
                        .iter()
                        .find(|s| s.id == src_id)
                        .map(|s| if !s.path.is_empty() { s.path.clone() } else { s.name.clone() })
                        .unwrap_or_else(|| cl.name.clone());
                    self.request = Some(MtRequest::RevealInFiles(key));
                }
            }
            MtCmd::LinkMedia => {
                let Some(c) = focus else { return Ok(None) };
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Link Media")
                    .add_filter("Audio", &["wav", "wave", "bwf", "aif", "aiff", "flac", "mp3", "ogg", "m4a", "caf"])
                    .pick_file()
                {
                    self.checkpoint();
                    let res: Result<(), String> = self.mt.as_mut().map_or(Ok(()), |m| {
                        let src = m.relink_clip_media(c, &path).map_err(e)?;
                        self.peak_cache.remove(&src);
                        Ok(())
                    });
                    self.drop_checkpoint_if_unchanged();
                    res?;
                }
            }
            MtCmd::StretchMode(enable) => {
                let targets: Vec<ClipId> = if sel.is_empty() { focus.into_iter().collect() } else { sel.to_vec() };
                for c in targets {
                    if !enable {
                        mt.set_clip_stretch(c, 1.0).map_err(e)?;
                    } else if mt.clip(c).is_some_and(|cl| (cl.stretch - 1.0).abs() < 1e-4) {
                        mt.set_clip_stretch(c, 1.0).map_err(e)?;
                        // Open Stretch Properties right away when enabling from 100%.
                        if Some(c) == focus
                            && let Some(cl) = mt.clip(c)
                        {
                            let sr = f64::from(mt.rate().max(1));
                            self.stretch_props = Some(StretchPropsForm {
                                clip: c,
                                ratio_pct: cl.stretch * 100.0,
                                base_secs: cl.length as f64 / sr / cl.stretch.max(0.01),
                            });
                        }
                    }
                }
            }
            MtCmd::StretchProperties => {
                if let Some(c) = focus
                    && let Some(cl) = mt.clip(c)
                {
                    let sr = f64::from(mt.rate().max(1));
                    let ratio = if cl.stretch.is_finite() && cl.stretch > 0.0 { cl.stretch } else { 1.0 };
                    self.stretch_props = Some(StretchPropsForm { clip: c, ratio_pct: ratio * 100.0, base_secs: (cl.length as f64 / sr) / ratio });
                }
            }
            other => return Ok(Some(other)),
        }
        Ok(None)
    }
}
