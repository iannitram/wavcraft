//! Document-scoped window actions for zoom, tools, transport toggles, dialogs, and transcript.

use crate::app::*;

impl WaveApp {
    /// Window actions that operate on the open document's view, transport, dialogs, or transcript.
    pub(in crate::app) fn run_window_doc_action(
        &mut self,
        id: ActionId,
        ctx: &egui::Context,
        frames: usize,
        width: f32,
        playhead: usize,
    ) -> Result<bool, String> {
        match id {
            ActionId::ZoomIn => self.view.zoom_at(f64::from(self.settings.zoom_factor), width * 0.5, width, frames),
            ActionId::ZoomOut => self.view.zoom_at(1.0 / f64::from(self.settings.zoom_factor), width * 0.5, width, frames),
            ActionId::ZoomInAtIn => self.view.zoom_around_frame(f64::from(self.settings.zoom_factor), self.selection.start() as f64, width, frames),
            ActionId::ZoomInAtOut => self.view.zoom_around_frame(f64::from(self.settings.zoom_factor), self.selection.end() as f64, width, frames),
            id if actions::zoom_preset_slot(id).is_some() => {
                let slot = actions::zoom_preset_slot(id).unwrap_or(0);
                let rate = self.doc.as_ref().map_or(1, Document::sample_rate);
                self.view.zoom_to_span(self.settings.zoom_presets.0[slot] * f64::from(rate), width, frames);
            }
            ActionId::ZoomOutFull => self.fit_on_next_frame = true,
            ActionId::ZoomAmpIn => self.amp_zoom.by(2.0),
            ActionId::ZoomAmpOut => self.amp_zoom.by(0.5),
            ActionId::ZoomAmpReset => self.amp_zoom = AmpZoom::full(),
            ActionId::ChannelsLayered => self.set_channel_layout(ChannelLayout::Layered),
            ActionId::ChannelsStacked => self.set_channel_layout(ChannelLayout::Stacked),
            ActionId::ToolSelect => self.tool = Tool::Select,
            ActionId::ToolHand => self.tool = Tool::Hand,
            ActionId::ToolZoom => self.tool = Tool::Zoom,
            ActionId::ToolMarquee => self.tool = Tool::Marquee,
            ActionId::ToolLasso => self.tool = Tool::Lasso,
            ActionId::ZoomToSelection if !self.selection.is_empty() => {
                let (a, b) = (self.selection.start() as f64, self.selection.end() as f64);
                self.view.frames_per_px = ((b - a) / f64::from(width)).max(1.0 / 64.0);
                self.view.start = a;
                self.view.clamp(width, frames);
            }
            ActionId::SelectCurrentView => self.selection = Selection::visible(&self.view, width, frames),
            ActionId::SetIn => {
                let end = self.selection.end().max(playhead);
                self.selection = Selection { anchor: playhead, head: end };
            }
            ActionId::SetOut => {
                let start = self.selection.start().min(playhead);
                self.selection = Selection { anchor: start, head: playhead };
            }
            ActionId::Play => match self.transport.mode {
                Mode::Stopped => self.start_play(),
                Mode::Paused => self.resume_play(),
                Mode::Playing => {}
            },
            ActionId::Pause => self.pause_play(),
            ActionId::Stop => self.stop_play(),
            ActionId::ShuttleBack => self.shuttle_key('j', ctx.input(|i| i.key_down(Key::K))),
            ActionId::ShuttleStop => self.shuttle_key('k', false),
            ActionId::ShuttleForward => self.shuttle_key('l', ctx.input(|i| i.key_down(Key::K))),
            ActionId::ToggleLoop => {
                self.transport.looping = !self.transport.looping;
                self.player.set_looping(self.transport.looping);
            }
            ActionId::Rewind => self.step_playhead(-1),
            ActionId::FastForward => self.step_playhead(1),
            ActionId::PlayheadPrev => self.move_playhead(false),
            ActionId::PlayheadNext => self.move_playhead(true),
            ActionId::ToggleRoll => self.transport.roll = !self.transport.roll,
            ActionId::ToggleSkipSelection => self.transport.skip_selection = !self.transport.skip_selection,
            ActionId::ToggleReturnOnStop => self.transport.return_on_stop = !self.transport.return_on_stop,
            ActionId::ToggleAutoScroll => {
                let next = if self.settings.autoscroll == settings::AutoScroll::Off { "pagewise" } else { "off" };
                let _ = self.pref_set("autoscroll", next);
                self.transport.auto_scroll = true;
            }
            ActionId::FollowPage => {
                let _ = self.pref_set("autoscroll", "pagewise");
                self.transport.auto_scroll = true;
            }
            ActionId::FollowCenter => {
                let _ = self.pref_set("autoscroll", "centred");
                self.transport.auto_scroll = true;
            }
            ActionId::EditTempo => self.tempo_dialog = Some((self.tempo.bpm_text(), self.tempo.meter_text())),
            ActionId::InsertSilence if self.editor.is_some() => {
                let rate = self.editor.as_ref().map_or(0, |e| e.history.current().sample_rate());
                self.insert_silence = Some(self.time_format.format_with(rate as usize, rate, &self.tempo));
            }
            ActionId::InsertFile => self.pick_insert_file(ctx)?,
            ActionId::ConvertSampleType if self.editor.is_some() => {
                let doc = self.editor.as_ref().map(|e| e.history.current().clone());
                self.convert_dialog = doc.map(|d| {
                    let mut dialog = ConvertDialog::new(d.sample_rate(), d.channel_count());
                    dialog.restore(&self.settings);
                    dialog
                });
            }
            ActionId::InterpretSampleRate if self.editor.is_some() => {
                self.interpret = self.editor.as_ref().map(|e| e.history.current().sample_rate().to_string());
            }
            ActionId::ExtractChannels => return self.start_extract(ctx).map(|()| false),
            ActionId::ExportRanges => return Err("Export Audio of Range Markers needs a folder: use the menu, or EXPORT_RANGES <folder>".to_string()),
            ActionId::TranscriptFind => {
                self.transcript_search_open = true;
                self.transcript_search_focus = true;
            }
            ActionId::TranscriptFindNext => return self.transcript_find_nav(true),
            ActionId::TranscriptFindPrev => return self.transcript_find_nav(false),
            ActionId::TranscriptExportText | ActionId::TranscriptExportSrt => {
                return self.export_transcript(id == ActionId::TranscriptExportSrt).map(|()| false);
            }
            ActionId::RepeatLastDialog => return self.run_repeat_last_dialog(id, ctx),
            ActionId::StatsShow => self.stats.show = true,
            ActionId::StatsGotoPeak => self.stats_nav(Nav::Peak)?,
            ActionId::StatsNextClip => self.stats_nav(Nav::NextClip)?,
            ActionId::StatsPrevClip => self.stats_nav(Nav::PrevClip)?,
            _ => return Err(format!("{} is not available now", actions::action(id).menu)),
        }
        Ok(false)
    }

    /// Reopen the dialog for the last repeatable command, or run it immediately.
    pub(in crate::app) fn run_repeat_last_dialog(&mut self, id: ActionId, ctx: &egui::Context) -> Result<bool, String> {
        let Some(editor) = self.editor.as_ref() else { return Err("no file is open".to_string()) };
        match editor.repeat_dialog(&self.selection_range()) {
            RepeatDialog::Unavailable => return Err(format!("{} is not available now", actions::action(id).menu)),
            RepeatDialog::Effect(i, params) => {
                self.stop_effect_preview();
                self.effect_dialog = EffectDialog::new(i, Some(params));
            }
            RepeatDialog::InsertSilence(frames) => {
                let rate = self.editor.as_ref().map_or(0, |e| e.history.current().sample_rate());
                self.insert_silence = Some(self.time_format.format_with(frames as usize, rate, &self.tempo));
            }
            RepeatDialog::RunNow => return self.run_action(ActionId::RepeatLast, ctx),
        }
        Ok(false)
    }
}
