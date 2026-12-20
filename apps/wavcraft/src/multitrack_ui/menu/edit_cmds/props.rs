//! Clip dialog triggers, media reveal/relink, and stretch menu commands.

use wavcraft_core::multitrack::soundcraft_model::ClipId;

use super::mt_err;
use crate::multitrack_ui::menu::dialogs::{ClipColorForm, InlineGainForm, InlineRenameForm, MatchLoudnessForm, StretchPropsForm};
use crate::multitrack_ui::menu::types::{MtCmd, MtRequest};
use crate::multitrack_ui::{MtView, PropsForm};

impl MtView {
    /// Execute clip property dialogs, loudness/gain/color/rename triggers, media commands, and stretch actions.
    pub(super) fn run_clip_props_cmd(&mut self, cmd: MtCmd, sel: &[ClipId], focus: Option<ClipId>) -> Result<Option<MtCmd>, String> {
        let Some(mt) = self.mt.as_mut() else { return Err("no session is open".into()) };
        match cmd {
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
                        let src = m.relink_clip_media(c, &path).map_err(mt_err)?;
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
                        mt.set_clip_stretch(c, 1.0).map_err(mt_err)?;
                    } else if mt.clip(c).is_some_and(|cl| (cl.stretch - 1.0).abs() < 1e-4) {
                        mt.set_clip_stretch(c, 1.0).map_err(mt_err)?;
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
