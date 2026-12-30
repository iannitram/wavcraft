//! Window-level action dispatcher for global UI switches and time-format actions.

use crate::app::*;

impl WaveApp {
    /// The actions the window carries out itself: zoom, In/Out points at the playhead, and the
    /// Insert Silence dialog.
    pub(in crate::app) fn run_window_action(&mut self, id: ActionId, ctx: &egui::Context) -> Result<bool, String> {
        if let Some(res) = self.run_window_global_action(id)? {
            return Ok(res);
        }
        let frames = self.doc.as_ref().map_or(0, Document::frames);
        if let Some(res) = self.run_window_time_action(id, frames)? {
            return Ok(res);
        }
        if frames == 0 && !matches!(id, ActionId::InsertSilence | ActionId::InsertFile | ActionId::EditTempo) {
            return Err("no file is open".to_string());
        }
        let width = self.editor_width.max(1.0);
        // Where play is, or the cursor when stopped.
        let playhead = if self.playhead_live() && !self.previewing { self.player.position() } else { self.selection.start() };
        self.run_window_doc_action(id, ctx, frames, width, playhead)
    }

    /// Window actions that need no open document (sync switches, face, meters, spectral view).
    pub(in crate::app) fn run_window_global_action(&mut self, id: ActionId) -> Result<Option<bool>, String> {
        if matches!(id, ActionId::ViewSyncSelection | ActionId::ViewSyncZoom | ActionId::ViewSyncPlayhead) {
            self.toggle_sync(id);
            return Ok(Some(false));
        }
        match id {
            ActionId::ViewFaceStudio => return self.set_face(settings::Face::Studio).map(|()| Some(false)),
            ActionId::ViewFacePodcast => return self.set_face(settings::Face::Podcast).map(|()| Some(false)),
            ActionId::MeterInputToggle => self.set_meter_input(!self.meter_input),
            ActionId::MeterInputArm => self.set_meter_input(true),
            ActionId::MicCheck => {
                self.mic_dialog.get_or_insert(MicDialog { secs: 5.0, result: None });
            }
            ActionId::SpectralResolutionUp => self.step_resolution(1),
            ActionId::SpectralResolutionDown => self.step_resolution(-1),
            ActionId::SpectralScaleMoreLog
            | ActionId::SpectralScaleMoreLinear
            | ActionId::SpectralScaleFullLog
            | ActionId::SpectralScaleFullLinear => self.step_freq_scale(id),
            // The Podcast face has no spectral display, so Shift+D leaves Studio's as it is.
            ActionId::ViewSpectralToggle if self.face == settings::Face::Podcast => {
                return Err("the Podcast face has no Spectral Frequency Display".to_string());
            }
            ActionId::ViewSpectralToggle => {
                let shown = self.panels.is_shown("spectral");
                self.set_panel("spectral", !shown);
            }
            _ => return Ok(None),
        }
        Ok(Some(false))
    }

    /// Time format switching, frame snapping, and Go to Time actions.
    pub(in crate::app) fn run_window_time_action(&mut self, id: ActionId, frames: usize) -> Result<Option<bool>, String> {
        let fmt = match id {
            ActionId::TimeDecimal => Some(TimeFormat::Decimal),
            ActionId::TimeCompact => Some(TimeFormat::Compact),
            ActionId::TimeSamples => Some(TimeFormat::Samples),
            ActionId::TimeSmpte24 => Some(TimeFormat::Smpte24),
            ActionId::TimeSmpte25 => Some(TimeFormat::Smpte25),
            ActionId::TimeSmpte2997Df => Some(TimeFormat::Smpte2997Df),
            ActionId::TimeSmpte2997Ndf => Some(TimeFormat::Smpte2997Ndf),
            ActionId::TimeSmpte30 => Some(TimeFormat::Smpte30),
            ActionId::TimeSmpte5994 => Some(TimeFormat::Smpte5994),
            ActionId::TimeCd75 => Some(TimeFormat::Cd75),
            ActionId::TimeBarsBeats => Some(TimeFormat::BarsBeats),
            _ => None,
        };
        if id == ActionId::TimeCustom {
            // Switch to the kept rate and offer to change it.
            self.set_time_format(TimeFormat::Custom(self.settings.custom_fps));
            self.custom_fps_dialog = Some(self.settings.custom_fps.to_string());
            return Ok(Some(false));
        }
        if id == ActionId::SnapFrames {
            self.snap_frames = !self.snap_frames;
            return Ok(Some(false));
        }
        if let Some(fmt) = fmt {
            self.set_time_format(fmt);
            return Ok(Some(false));
        }
        if id == ActionId::GotoTime {
            if frames == 0 {
                return Err("no file is open".to_string());
            }
            self.set_panel("time", true);
            self.goto = Some(self.fmt_time(self.selection.start()));
            return Ok(Some(false));
        }
        Ok(None)
    }
}
