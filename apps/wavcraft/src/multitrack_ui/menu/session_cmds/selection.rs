//! Clip selection, time selection, and clip grouping commands for the Multitrack Editor.

use wavcraft_core::multitrack::soundcraft_model::{ClipId, TrackId};

use crate::multitrack_ui::MtView;
use crate::multitrack_ui::menu::types::{MtCmd, soundcraft_range};

impl MtView {
    /// Handles selection and grouping menu commands, returning `Ok(true)` when the command was consumed.
    pub(super) fn run_selection_cmd(
        &mut self,
        cmd: &MtCmd,
        sel: &[ClipId],
        focus: Option<ClipId>,
        track: Option<TrackId>,
        view: (f32, f32),
    ) -> Result<bool, String> {
        let Some(mt) = self.mt.as_mut() else { return Err("no session is open".into()) };
        let ph = mt.session.edit.playhead;
        let e = |e: wavcraft_core::multitrack::MtError| e.to_string();
        match cmd {
            MtCmd::SelectAll => {
                let all = mt.session.all_clips().filter(|c| mt.clip_visible(c.id)).map(|c| c.id).collect();
                self.select_clips(all);
            }
            MtCmd::DeselectAll => self.select_clips(Vec::new()),
            MtCmd::AllClipsInTrack | MtCmd::NextClipInTrack | MtCmd::ClipsToEndOfTrack => {
                let Some(t) = track.and_then(|t| mt.session.track(t)) else { return Ok(true) };
                let clips = t.clips();
                let picked: Vec<ClipId> = match cmd {
                    MtCmd::AllClipsInTrack => clips.iter().map(|c| c.id).collect(),
                    MtCmd::NextClipInTrack => {
                        let after = focus.and_then(|f| clips.iter().find(|c| c.id == f)).map_or(ph - 1, |c| c.start);
                        clips.iter().find(|c| c.start > after).or(clips.first()).map(|c| c.id).into_iter().collect()
                    }
                    _ => clips.iter().filter(|c| c.end() > ph).map(|c| c.id).collect(),
                };
                self.select_clips(picked);
            }
            MtCmd::ClipsToStartOfSession => {
                let picked = mt.session.all_clips().filter(|c| c.start < ph).map(|c| c.id).collect();
                self.select_clips(picked);
            }
            MtCmd::ClipsToEndOfSession => {
                let picked = mt.session.all_clips().filter(|c| c.end() > ph).map(|c| c.id).collect();
                self.select_clips(picked);
            }
            MtCmd::ClipsOfType(t) => {
                let picked = mt.clips_of_type(*t).into_iter().map(|(_, c)| c).collect();
                self.select_clips(picked);
            }
            MtCmd::SelectViewTime => mt.set_selection(f64::from(view.0), f64::from(view.1)).map_err(e)?,
            MtCmd::SelectAllTime => mt.set_selection(0.0, mt.end_seconds()).map_err(e)?,
            MtCmd::SelectAroundClips => {
                let spans: Vec<(i64, i64)> = sel.iter().filter_map(|c| mt.clip(*c)).map(|c| (c.start, c.end())).collect();
                if let (Some(a), Some(b)) = (spans.iter().map(|s| s.0).min(), spans.iter().map(|s| s.1).max()) {
                    mt.session.edit.selection = soundcraft_range(a, b);
                }
            }
            MtCmd::ClearTimeSelection => mt.session.edit.selection = soundcraft_range(ph, ph),
            MtCmd::GroupClips => {
                mt.group_clips(sel).map_err(e)?;
            }
            MtCmd::SuspendGroups => self.suspend_groups = !self.suspend_groups,
            MtCmd::RemoveFromGroup => {
                if let Some(c) = focus {
                    mt.remove_from_group(c);
                }
            }
            MtCmd::Ungroup => mt.ungroup_clips(sel),
            _ => return Ok(false),
        }
        Ok(true)
    }
}
