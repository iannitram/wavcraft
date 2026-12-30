//! Transport panel controls, button state, and rewind/fast-forward hold interaction.

use crate::app::*;

impl WaveApp {
    /// The Transport panel: Play, Pause, Stop, Loop, go to start / end, the marker buttons, the
    /// options and the current time.
    pub(in crate::app) fn transport_panel(&mut self, ui: &mut egui::Ui) {
        let mut chosen: Option<ActionId> = None;
        let rate = self.doc.as_ref().map_or(0, Document::sample_rate);
        let enabled = self.doc.is_some() && self.saving.is_none();
        let t = self.transport;
        let auto_scroll = self.settings.autoscroll;
        // Rewind / Fast Forward: (direction held down, direction clicked).
        let (mut held, mut stepped) = (None, None);
        // Record is live with no file open, so each other button is enabled on its own.
        let mac = cfg!(target_os = "macos");
        let marker_tip = |text: &str, id: ActionId| {
            let keys = self.keymap.menu_text(Command::Action(id), mac);
            if keys.is_empty() { text.to_string() } else { format!("{text} ({keys})") }
        };
        let previous_tip = marker_tip("Playhead to the previous marker", ActionId::MarkerPrev);
        let next_tip = marker_tip("Playhead to the next marker", ActionId::MarkerNext);
        let recording = self.rec.is_active();
        let mut record = false;
        ui.horizontal_wrapped(|ui| {
            {
                let mut button = |ui: &mut egui::Ui, label: &str, tip: &str, id: ActionId, on: bool| {
                    if ui.add_enabled(enabled, egui::Button::new(label).selected(on)).on_hover_text(tip).clicked() {
                        chosen = Some(id);
                    }
                };
                button(ui, "|◀ Start", "Go to start (Home)", ActionId::CursorToStart, false);
                button(ui, "◀ Marker", &previous_tip, ActionId::MarkerPrev, false);
                for (label, tip, dir) in [
                    ("◀◀", "Rewind: click to step back a second, hold to shuttle backward (J plays backward)", -1i8),
                    ("▶▶", "Fast Forward: click to step on a second, hold to shuttle forward (L plays forward)", 1),
                ] {
                    let r = ui.add_enabled(enabled, egui::Button::new(label)).on_hover_text(tip);
                    if r.is_pointer_button_down_on() {
                        held = Some(dir);
                    }
                    if r.clicked() {
                        stepped = Some(dir);
                    }
                }
                button(ui, "▶ Play", "Play (Space)", ActionId::Play, t.mode == Mode::Playing);
                button(ui, "❚❚ Pause", "Pause; again to resume", ActionId::Pause, t.mode == Mode::Paused);
                button(ui, "■ Stop", "Stop", ActionId::Stop, false);
                record = ui.add(egui::Button::new(tr("transport.record")).selected(recording)).on_hover_text(tr("transport.record_hint")).clicked();
                button(ui, "Marker ▶", &next_tip, ActionId::MarkerNext, false);
                button(ui, "End ▶|", "Go to end (End)", ActionId::CursorToEnd, false);
                ui.separator();
                button(ui, "Loop", "Repeat the selection, or the view with nothing selected", ActionId::ToggleLoop, t.looping);
                button(
                    ui,
                    "Pre/Post-Roll",
                    "Play a selection from a little before it to a little after it (set the times in Preferences › Playback and Recording)",
                    ActionId::ToggleRoll,
                    t.roll,
                );
                button(
                    ui,
                    "Skip Selection",
                    "Play around the selection, skipping it, to hear a cut",
                    ActionId::ToggleSkipSelection,
                    t.skip_selection,
                );
                button(
                    ui,
                    "Return on Stop",
                    "Stop puts the cursor back where play started (Shift+X)",
                    ActionId::ToggleReturnOnStop,
                    t.return_on_stop,
                );
                button(
                    ui,
                    "Auto-Scroll",
                    "The view follows the playhead; moving it by hand turns this off for the play",
                    ActionId::ToggleAutoScroll,
                    auto_scroll != settings::AutoScroll::Off && t.auto_scroll,
                );
                button(
                    ui,
                    if auto_scroll == settings::AutoScroll::Centred { "Centered" } else { "Pagewise" },
                    "How auto-scroll follows: click to switch",
                    if auto_scroll == settings::AutoScroll::Centred { ActionId::FollowPage } else { ActionId::FollowCenter },
                    false,
                );
            }
            let live = self.playhead_live();
            let frame = if live { self.player.position() } else { self.head_scrub.pos.unwrap_or(self.selection.start()) };
            ui.separator();
            ui.monospace(self.time_format.format_with(frame, rate.max(1), &self.tempo));
            ui.label(t.mode.name());
            let speed = if self.player.is_playing() { self.player.speed() } else { 0.0 };
            ui.monospace(format!("Speed {}", transport::speed_label(speed))).on_hover_text("Playback speed; L, J and K shuttle");
        });
        self.apply_transport_panel_events(ui, record, held, stepped, chosen);
    }

    /// Handle Record, held Rewind/Fast Forward shuttle, step clicks, and chosen button actions.
    pub(in crate::app) fn apply_transport_panel_events(
        &mut self,
        ui: &egui::Ui,
        record: bool,
        held: Option<i8>,
        stepped: Option<i8>,
        chosen: Option<ActionId>,
    ) {
        if record {
            self.record_now(ui.ctx());
        }
        let now = ui.input(|i| i.time);
        match held {
            Some(dir) => {
                let since = *self.hold.since.get_or_insert(now);
                if !self.hold.engaged && now - since > transport::HOLD_SECS {
                    self.hold.engaged = true;
                    self.transport.shuttle = transport::Shuttle { level: dir * transport::HOLD_LEVEL, nudge: 0 };
                    self.apply_shuttle();
                }
                ui.ctx().request_repaint();
            }
            None => {
                if self.hold.since.take().is_some() && self.hold.engaged {
                    self.hold.engaged = false;
                    self.hold.suppress_click = true;
                    self.transport.shuttle.stop();
                    self.pause_play();
                }
            }
        }
        if let Some(dir) = stepped
            && !std::mem::take(&mut self.hold.suppress_click)
        {
            self.step_playhead(dir);
        }
        if let Some(id) = chosen {
            let _ = self.run_action(id, ui.ctx());
        }
    }
}
