//! Dispatching docked/floating panel bodies by panel ID.

use crate::app::*;

impl WaveApp {
    /// The body of a docked panel.
    pub(in crate::app) fn panel_body(&mut self, id: &str, ui: &mut egui::Ui) {
        match id {
            "history" => self.history_panel(ui),
            "tools" => self.tools_panel(ui),
            "selection" => self.selection_view_panel(ui),
            "time" => self.time_panel(ui),
            "zoom" => self.zoom_panel(ui),
            // Window › Frequency Analysis: a docked panel like the others (Window menu, zones, tabs).
            "freq" => {
                let doc = self.editor.as_ref().map(|e| e.history.current().clone());
                let channels = self.editor.as_ref().map_or(wavcraft_core::ChannelMask::ALL, |e| e.channels);
                let sel = self.selection_range();
                self.freq.show(ui, doc.as_ref(), channels, sel);
            }
            "markers" => self.markers_panel(ui),
            "playlist" => self.playlist_panel(ui),
            "properties" => self.properties_panel(ui),
            "transport" => self.transport_panel(ui),
            "match" => self.match_panel(ui),
            "files" => self.files_panel(ui),
            "findings" => {
                self.ab_toggle(ui);
                let enabled =
                    self.editor.as_ref().is_some_and(|e| e.enabled(ActionId::EpisodeCheck, &self.selection_range())) && self.saving.is_none();
                let run = actions::action(ActionId::EpisodeCheck).menu;
                let line = "Run Episode Check to see findings.";
                let Some(doc) = self.doc.as_ref() else {
                    empty_run(ui, false, enabled, line, run);
                    return;
                };
                let current = self.editor.as_ref().map(|e| e.history.current().clone());
                let scanned = self.check_run.checked_for(self.doc_id).is_some();
                let fresh = current.as_ref().filter(|_| scanned).and_then(|c| self.check_run.summary_loudness(c, ui.ctx()));
                let Some(checked) = self.check_run.checked_for(self.doc_id) else {
                    if empty_run(ui, true, enabled, line, run) {
                        let r = self.run_action(ActionId::EpisodeCheck, ui.ctx()).map(|_| ());
                        self.report(r);
                    }
                    return;
                };
                let rows = wavcraft_core::check::list::rows(&checked.report, doc.sample_rate());
                let mp3 = Mp3Options { bitrate_kbps: self.mp3_bitrate, mono: self.mp3_mono };
                let channels = current.as_ref().map_or_else(|| checked.state.channel_count(), |c| c.channel_count());
                let summary = wavcraft_core::check::summary::Summary::new(&fresh.unwrap_or(checked.loudness), channels, &checked.report)
                    .with_mp3(mp3, channels);
                let stale = self.check_run.stale_for(self.doc_id, self.editor.as_ref().map(|e| e.history.current()));
                let summary = summary.with_stale(stale);
                let selection = self.selection.start() as u64..self.selection.end() as u64;
                let current = rows.iter().position(|row| row.range == selection);
                let fixes = check_fix::fix_labels(&checked.report);
                let can_fix = self.fix_blocked().is_none();
                if stale {
                    ui.small("Stale: scan again");
                }
                let (clicked, fix_clicked) = egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| crate::check_panel::findings_list(ui, &rows, current, &fixes, can_fix))
                    .inner;
                crate::check_panel::summary_box(ui, &summary);
                if let Some(index) = clicked {
                    let _ = self.control_request(&format!("CHECK click {index}"), ui.ctx());
                }
                if let Some(index) = fix_clicked {
                    let _ = self.control_request(&format!("CHECK fix {index}"), ui.ctx());
                }
            }
            "transcript" => {
                let transcript = self.editor.as_ref().and_then(|e| e.history.current().transcript()).cloned();
                let Some(transcript) = transcript else {
                    let has_file = self.editor.is_some();
                    let enabled =
                        self.editor.as_ref().is_some_and(|e| e.enabled(ActionId::TranscriptRun, &self.selection_range())) && self.saving.is_none();
                    let line = "Run Transcribe to see the transcript.";
                    if empty_run(ui, has_file, enabled, line, &menus::bar::TRANSCRIBE.label()) {
                        let r = self.run_action(ActionId::TranscriptRun, ui.ctx()).map(|_| ());
                        self.report(r);
                    }
                    return;
                };
                // L5.5: the search box, opened by Ctrl+F, holding the query; typing in it starts a
                // new search, so the chosen match is cleared.
                if self.transcript_search_open {
                    let focus = std::mem::take(&mut self.transcript_search_focus);
                    let response = ui.text_edit_singleline(&mut self.transcript_query);
                    if focus {
                        response.request_focus();
                    }
                    if response.changed() {
                        self.transcript_find_row = None;
                    }
                }
                let matched = self.transcript_matched();
                let current = self.transcript_current;
                let rows = crate::transcript_panel::finder_rows(&transcript);
                let ((clicked, drag), finder_action) =
                    crate::transcript_panel::words_and_finder(ui, &transcript.words, current, &matched, &rows, &mut self.finder);
                if let Some(index) = clicked {
                    let _ = self.control_request(&format!("TRANSCRIPT click {index}"), ui.ctx());
                }
                if let Some((first, last)) = drag {
                    let _ = self.control_request(&format!("TRANSCRIPT select {first} {last}"), ui.ctx());
                }
                if let Some(action) = finder_action {
                    self.finder_action(action, &transcript, ui.ctx());
                }
            }
            "rack" => {
                if self.mtv.show {
                    self.mtv.rack_ui(ui);
                } else {
                    let can_apply = self.editor.is_some() && self.saving.is_none() && self.running.is_none();
                    let playing = self.player.is_playing();
                    self.rack.show(ui, playing, playing || self.doc.is_some(), can_apply);
                }
            }
            _ => {}
        }
    }
}
