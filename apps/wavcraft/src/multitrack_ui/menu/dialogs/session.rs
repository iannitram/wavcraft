//! Session-level modal dialogs: Session Properties and Add Tracks.

use wavcraft_core::multitrack::soundcraft_model::ChannelFormat;

use crate::multitrack_ui::MtView;

impl MtView {
    /// Render and apply the Session Properties modal dialog while open.
    pub(super) fn session_props_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.session_props.take() else { return };
        let (rate, bits) = self.mt.as_ref().map_or((0, 0), |m| (m.rate(), wavcraft_core::multitrack::bits_of(m.session.bit_depth)));
        let (mut keep, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("Session Properties").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
            egui::Grid::new("session-props").num_columns(2).show(ui, |ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut f.name);
                ui.end_row();
                ui.label("Sample Rate:");
                ui.label(format!("{rate} Hz"));
                ui.end_row();
                ui.label("Bit Depth:");
                ui.label(if bits == 32 { "32 (float)".to_string() } else { bits.to_string() });
                ui.end_row();
                ui.label("Tempo:");
                ui.add(egui::DragValue::new(&mut f.tempo).range(5.0..=1000.0).speed(0.5).suffix(" beats/minute"));
                ui.end_row();
                ui.label("Time Signature:");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut f.beats).range(1..=32));
                    ui.label("/");
                    egui::ComboBox::from_id_salt("beat-unit").selected_text(f.beat_unit.to_string()).show_ui(ui, |ui| {
                        for u in [2, 4, 8, 16] {
                            ui.selectable_value(&mut f.beat_unit, u, u.to_string());
                        }
                    });
                });
                ui.end_row();
            });
            ui.horizontal(|ui| {
                ok = ui.button("OK").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if ok {
            self.checkpoint();
            let r = self.mt.as_mut().map(|m| {
                m.set_name(&f.name).map(|_| ())?;
                m.set_tempo_bpm(f.tempo).map(|_| ())?;
                m.set_time_signature(f.beats, f.beat_unit).map(|_| ())
            });
            self.drop_checkpoint_if_unchanged();
            match r {
                Some(Err(e)) => {
                    self.message = Some(e.to_string());
                    self.session_props = Some(f);
                }
                _ => self.message = None,
            }
        } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.session_props = Some(f);
        }
    }

    /// Render and apply the Add Tracks modal dialog while open.
    pub(super) fn add_tracks_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.add_tracks.take() else { return };
        let (mut keep, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("Add Tracks").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
            egui::Grid::new("add-tracks").num_columns(2).show(ui, |ui| {
                ui.label("Add:");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut f.count).range(1..=64));
                    ui.radio_value(&mut f.bus, false, "Audio Tracks");
                    ui.radio_value(&mut f.bus, true, "Bus Tracks");
                });
                ui.end_row();
                ui.label("Channels:");
                egui::ComboBox::from_id_salt("add-tracks-format").selected_text(f.format.label()).show_ui(ui, |ui| {
                    for fmt in [ChannelFormat::Mono, ChannelFormat::Stereo, ChannelFormat::Surround51] {
                        ui.selectable_value(&mut f.format, fmt, fmt.label());
                    }
                });
                ui.end_row();
            });
            ui.horizontal(|ui| {
                ok = ui.button("OK").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if ok {
            self.checkpoint();
            let mut failure = None;
            if let Some(m) = self.mt.as_mut() {
                for _ in 0..f.count {
                    let r = if f.bus { m.add_bus_track(None, f.format).map(|_| ()) } else { m.add_track_format(None, f.format).map(|_| ()) };
                    if let Err(e) = r {
                        failure = Some(e.to_string());
                        break;
                    }
                }
            }
            self.drop_checkpoint_if_unchanged();
            self.message = failure;
        } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.add_tracks = Some(f);
        }
    }
}
