//! Control-channel dispatch handlers for `STATE`.

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `STATE`.
    pub(in crate::app) fn control_dispatch_group_04_state(&mut self, ctx: &egui::Context) -> String {
        let sel = |s: &Self| format!("{}-{}", s.selection.start(), s.selection.end());
        {
            let busy = self.op_running()
                || self.opening.is_some()
                || !self.open_queue.is_empty()
                || self.appending.is_some()
                || self.inserting.is_some()
                || self.rebuilding.is_some()
                || self.saving.is_some()
                || self.running.is_some()
                || self.batch_write.is_some()
                || self.integrating.is_some()
                || self.making.is_some()
                || self.save_all.is_some();
            let progress = self.running.as_ref().map_or(0, |r| r.job.permille() / 10);
            let unsaved = u8::from(self.unsaved());
            let win = self.window_state(ctx);
            let rec_state = self.rec.state_fields();
            let width = self.editor_width.max(1.0);
            let (vzoom, ampscale, layout) = (self.amp_zoom.get(), self.settings.amp_scale.name(), self.settings.channel_layout.name());
            let zfactor = f64::from(self.settings.zoom_factor);
            let spectral = format!("{} {} {}{}", self.spectral_state(), self.freq_band_state(), self.status_state(), self.op_state());
            let view = format!(
                "tool={} right_click={} view={:.0}-{:.0} sync={}",
                self.tool.name(),
                if self.settings.right_click_menu { "menu" } else { "extend" },
                self.view.start,
                self.view.end(width),
                self.sync_text()
            );
            self.poll_transport();
            let t = &self.transport;
            let playhead = if self.playhead_live() { self.player.position() } else { self.head_scrub.pos.unwrap_or(self.selection.start()) };
            let speed = if self.player.is_playing() { self.player.speed() } else { 0.0 };
            let output = if !self.player.has_output() {
                "none"
            } else if self.player.info().test_sink {
                "sink"
            } else {
                "device"
            };
            let tstate = format!(
                "play={} pos={playhead} speed={speed} scrubspeed={} roll={} loop={} skip={} return={} follow={} autoscroll={} wraps={} output={output}",
                t.mode.name(),
                self.head_scrub.speed,
                u8::from(t.roll),
                u8::from(t.looping),
                u8::from(t.skip_selection),
                u8::from(t.return_on_stop),
                self.settings.autoscroll.name(),
                u8::from(self.follow_mode().is_some()),
                self.player.wraps()
            );
            match &self.editor {
                Some(e) => {
                    let doc = e.history.current();
                    format!(
                        "OK frames={} channels={} rate={} selection={} selch={} steps={} cursor={} busy={} meta={} progress={progress} unsaved={unsaved}{rec_state} {win} playing={} position={} device={} reopens={} {view} vzoom={vzoom:.2} ampscale={ampscale} zfactor={zfactor:.2} layout={layout} {tstate} {spectral} time_display={} tempo={} meter={} selection_text={} metronome={} countin={} snap_frames={} snap={} snapzero={} snaprc={} snaprf={} snapedges={} snapmarkers={} enabled={} custom_fps={} cursor_frame={} cursor_text={} clipboard={} clip_frames={} msel={} labels={} active={} undo={} redo={} band={} face={} step={} path={}",
                        doc.len_frames(),
                        doc.channel_count(),
                        doc.sample_rate(),
                        sel(self),
                        view::channels_text(e.channels, doc.channel_count()),
                        e.history.steps().len(),
                        e.history.cursor(),
                        u8::from(busy),
                        u8::from(self.include_meta),
                        u8::from(self.player.is_playing()),
                        self.player.position(),
                        self.player.device.replace(' ', "_"),
                        self.player.reopens(),
                        self.time_format.name(),
                        self.tempo.bpm_text(),
                        self.tempo.meter_text(),
                        self.selection_text(),
                        u8::from(self.player.metronome().on),
                        self.player.metronome().count_in_bars,
                        u8::from(self.snap_frames),
                        u8::from(e.snap.enabled),
                        u8::from(e.snap.zero_crossings),
                        u8::from(e.snap.ruler_coarse),
                        u8::from(e.snap.ruler_fine),
                        u8::from(e.snap.edges),
                        u8::from(e.snap.markers),
                        e.enabled_flags(),
                        self.settings.custom_fps,
                        self.selection.start(),
                        self.fmt_time(self.selection.start()),
                        e.current_clipboard + 1,
                        e.clipboard().map_or(0, |c| c.len_frames()),
                        {
                            let picked: Vec<String> = self.markers_ui.pick.indices(doc.markers()).iter().map(usize::to_string).collect();
                            if picked.is_empty() { "-".to_string() } else { picked.join(",") }
                        },
                        wavcraft_core::channels::labels(doc.source().channel_mask, doc.channel_count()).join(","),
                        e.channels.active(doc.channel_count()).iter().map(usize::to_string).collect::<Vec<_>>().join(","),
                        e.history.undo_label().unwrap_or("-"),
                        e.history.redo_label().unwrap_or("-"),
                        self.band_text(),
                        self.face.name(),
                        self.step.name(),
                        self.doc_path.display()
                    )
                }
                None => format!(
                    "OK frames=0 channels=0 rate=0 selection=0-0 selch=- steps=0 cursor=0 busy={} meta={} progress={progress} unsaved=0{rec_state} {win} playing={} position={} device={} reopens={} {view} vzoom={vzoom:.2} ampscale={ampscale} zfactor={zfactor:.2} layout={layout} {tstate} {spectral} time_display={} tempo={} meter={} selection_text=- metronome={} countin={} snap_frames={} snap={} snapzero={} snaprc={} snaprf={} snapedges={} snapmarkers={} enabled={} custom_fps={} cursor_frame=0 cursor_text=- clipboard=1 clip_frames=0 msel=- labels=- active=- undo=- redo=- band={} face={} step={} path=",
                    u8::from(busy),
                    u8::from(self.include_meta),
                    u8::from(self.player.is_playing()),
                    self.player.position(),
                    self.player.device.replace(' ', "_"),
                    self.player.reopens(),
                    self.time_format.name(),
                    self.tempo.bpm_text(),
                    self.tempo.meter_text(),
                    u8::from(self.player.metronome().on),
                    self.player.metronome().count_in_bars,
                    u8::from(self.snap_frames),
                    u8::from(self.settings.snap.enabled),
                    u8::from(self.settings.snap.zero_crossings),
                    u8::from(self.settings.snap.ruler_coarse),
                    u8::from(self.settings.snap.ruler_fine),
                    u8::from(self.settings.snap.edges),
                    u8::from(self.settings.snap.markers),
                    "",
                    self.settings.custom_fps,
                    self.band_text(),
                    self.face.name(),
                    self.step.name()
                ),
            }
        }
    }
}
