//! Command dispatch entry point and session, track, selection, insert, marker, and mixdown commands.

mod media;
mod selection;

use wavcraft_core::Document;
use wavcraft_core::multitrack::soundcraft_model::{ChannelFormat, ClipId};

use crate::multitrack_ui::MtView;
use crate::multitrack_ui::menu::dialogs::{AddTracksForm, SessionPropsForm};
use crate::multitrack_ui::menu::types::MtCmd;

impl MtView {
    /// Carry out a menu command; a refusal shows on the Multitrack bar.
    pub(crate) fn run_cmd(&mut self, cmd: MtCmd, doc: Option<&Document>) {
        let edits = cmd.edits();
        if edits {
            self.checkpoint();
        }
        let result = self.run_cmd_inner(cmd, doc);
        if edits {
            self.drop_checkpoint_if_unchanged();
        }
        match result {
            Ok(()) => self.message = None,
            Err(e) => self.message = Some(e),
        }
        self.sync_live_playback();
    }

    /// Dispatches a menu command to clip-edit, selection, media/mixdown, or track/session handlers.
    fn run_cmd_inner(&mut self, cmd: MtCmd, doc: Option<&Document>) -> Result<(), String> {
        let sel_range = self.selection_samples();
        let sel: Vec<ClipId> = self.sel_clips.clone();
        let focus = self.sel_clip.map(|(_, c)| c).or_else(|| sel.first().copied());
        let track = self.selected;
        let view = (self.scroll_x / self.px_per_sec.max(1.0), (self.scroll_x + self.last_lane_width) / self.px_per_sec.max(1.0));
        let Some(cmd) = self.try_run_edit_cmd(cmd, &sel, focus, track, sel_range)? else {
            return Ok(());
        };
        if self.mt.is_none() {
            return Err("no session is open".into());
        }
        if self.run_selection_cmd(&cmd, &sel, focus, track, view)? {
            return Ok(());
        }
        if self.run_media_cmd(&cmd, doc, &sel, track, sel_range)? {
            return Ok(());
        }
        let Some(mt) = self.mt.as_mut() else { return Err("no session is open".into()) };
        let e = |e: wavcraft_core::multitrack::MtError| e.to_string();
        match cmd {
            MtCmd::AddTrack(format) => {
                mt.add_track_format(None, format).map_err(e)?;
            }
            MtCmd::AddBus(format) => {
                mt.add_bus_track(None, format).map_err(e)?;
            }
            MtCmd::AddVideoTrack => {
                mt.add_video_track(None).map_err(e)?;
            }
            MtCmd::AddTracks => self.add_tracks = Some(AddTracksForm { count: 1, format: ChannelFormat::Stereo, bus: false }),
            MtCmd::DeleteEmptyTracks => {
                mt.delete_empty_tracks();
            }
            MtCmd::DeleteSelectedTrack => {
                if let Some(t) = track {
                    mt.remove_track(t).map_err(e)?;
                    self.selected = None;
                    self.sel_clips.retain(|c| mt.clip(*c).is_some());
                }
            }
            MtCmd::DuplicateSelectedTrack => {
                if let Some(t) = track {
                    let new = mt.duplicate_track(t).map_err(e)?;
                    if let Some(h) = self.track_heights.get(&t).copied() {
                        self.track_heights.insert(new, h);
                    }
                }
            }
            MtCmd::SessionProperties => {
                let (beats, beat_unit) = mt.time_signature();
                self.session_props = Some(SessionPropsForm { name: mt.name().to_string(), tempo: mt.tempo_bpm(), beats, beat_unit });
            }
            _ => {}
        }
        Ok(())
    }
}
