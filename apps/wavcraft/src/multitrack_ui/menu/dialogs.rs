//! Modal and inline dialog forms for Multitrack menu actions.

use wavcraft_core::multitrack::soundcraft_model::{ChannelFormat, ClipId, TrackId};

use super::super::MtView;

/// The Session Properties dialog's fields while it is open.
pub(crate) struct SessionPropsForm {
    pub(super) name: String,
    pub(super) tempo: f64,
    pub(super) beats: u32,
    pub(super) beat_unit: u32,
}

/// The Add Tracks dialog's fields while it is open.
pub(crate) struct AddTracksForm {
    pub(super) count: u32,
    pub(super) format: ChannelFormat,
    pub(super) bus: bool,
}

/// Clip > Match Clip Loudness dialog state.
pub(crate) struct MatchLoudnessForm {
    pub(super) clips: Vec<ClipId>,
    pub(super) target_lufs: f64,
}

/// Insert > Silence dialog state.
pub(crate) struct SilenceInsertForm {
    pub(super) track: TrackId,
    pub(super) at_secs: f64,
    pub(super) duration_secs: f64,
}

/// Stretch > Stretch Properties dialog state.
pub(crate) struct StretchPropsForm {
    pub(super) clip: ClipId,
    pub(super) ratio_pct: f64,
    pub(super) base_secs: f64,
}

/// Clip/Group Color full picker dialog state.
pub(crate) struct ClipColorForm {
    pub(super) clips: Vec<ClipId>,
    pub(super) rgb: [u8; 3],
}

/// Inline Clip Rename popover state.
pub(crate) struct InlineRenameForm {
    pub(super) clip: ClipId,
    pub(super) name: String,
    pub(super) focus: bool,
}

/// Inline Clip Gain popover state (`Shift+G`).
pub(crate) struct InlineGainForm {
    pub(super) clips: Vec<ClipId>,
    pub(super) gain_db: f32,
    pub(super) checkpointed: bool,
}

impl MtView {
    /// All Multitrack modal and inline dialogs while open.
    pub(crate) fn menu_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(mut f) = self.session_props.take() {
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
        if let Some(mut f) = self.add_tracks.take() {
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
        if let Some(mut f) = self.match_loudness.take() {
            let (mut keep, mut ok, mut cancel) = (true, false, false);
            egui::Window::new("Match Clip Loudness").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
                ui.label(format!("Adjust clip gain of {} selected clip(s) to target integrated loudness:", f.clips.len()));
                ui.horizontal(|ui| {
                    ui.label("Target Loudness:");
                    ui.add(egui::DragValue::new(&mut f.target_lufs).range(-40.0..=-6.0).speed(0.1).fixed_decimals(1).suffix(" LUFS"));
                });
                ui.horizontal(|ui| {
                    ok = ui.button("OK").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
            if ok {
                self.checkpoint();
                let r = self.mt.as_mut().map(|m| m.match_clips_loudness(&f.clips, f.target_lufs));
                self.drop_checkpoint_if_unchanged();
                match r {
                    Some(Err(e)) => self.message = Some(e.to_string()),
                    _ => self.message = None,
                }
            } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.match_loudness = Some(f);
            }
        }
        if let Some(mut f) = self.silence_insert.take() {
            let (mut keep, mut ok, mut cancel) = (true, false, false);
            egui::Window::new("Insert Silence").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Duration:");
                    ui.add(egui::DragValue::new(&mut f.duration_secs).range(0.01..=3600.0).speed(0.1).fixed_decimals(2).suffix(" s"));
                });
                ui.horizontal(|ui| {
                    ok = ui.button("OK").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
            if ok {
                self.checkpoint();
                let r = self.mt.as_mut().map(|m| m.add_silence_clip(f.track, f.at_secs, f.duration_secs));
                self.drop_checkpoint_if_unchanged();
                match r {
                    Some(Ok(cid)) => {
                        self.select_clips(vec![cid]);
                        self.message = None;
                    }
                    Some(Err(e)) => self.message = Some(e.to_string()),
                    None => {}
                }
            } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.silence_insert = Some(f);
            }
        }
        if let Some(mut f) = self.stretch_props.take() {
            let (mut keep, mut ok, mut cancel) = (true, false, false);
            egui::Window::new("Stretch Properties").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
                egui::Grid::new("stretch-props").num_columns(2).show(ui, |ui| {
                    ui.label("Stretch Ratio:");
                    ui.add(egui::DragValue::new(&mut f.ratio_pct).range(25.0..=400.0).speed(0.5).fixed_decimals(1).suffix(" %"));
                    ui.end_row();
                    ui.label("New Duration:");
                    let mut dur = (f.base_secs * (f.ratio_pct / 100.0)).max(0.01);
                    if ui.add(egui::DragValue::new(&mut dur).range(0.01..=36000.0).speed(0.05).fixed_decimals(3).suffix(" s")).changed()
                        && f.base_secs > 0.001
                    {
                        f.ratio_pct = ((dur / f.base_secs) * 100.0).clamp(25.0, 400.0);
                    }
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    ok = ui.button("OK").clicked();
                    if ui.button("Reset (100%)").clicked() {
                        f.ratio_pct = 100.0;
                    }
                    cancel = ui.button("Cancel").clicked();
                });
            });
            if ok {
                self.checkpoint();
                let r = self.mt.as_mut().map(|m| m.set_clip_stretch(f.clip, f.ratio_pct / 100.0));
                self.drop_checkpoint_if_unchanged();
                match r {
                    Some(Err(e)) => self.message = Some(e.to_string()),
                    _ => self.message = None,
                }
            } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.stretch_props = Some(f);
            }
        }
        if let Some(mut f) = self.clip_color.take() {
            let (mut keep, mut ok, mut reset_track, mut cancel) = (true, false, false, false);
            egui::Window::new("Clip / Group Color").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
                let mut c32 = crate::theme::rgb(f.rgb[0], f.rgb[1], f.rgb[2]);
                egui::color_picker::color_picker_color32(ui, &mut c32, egui::color_picker::Alpha::Opaque);
                f.rgb = [c32.r(), c32.g(), c32.b()];
                ui.add_space(crate::theme::metrics().space_s);
                ui.horizontal_wrapped(|ui| {
                    for (name, rgb) in wavcraft_core::multitrack::track_info::palette() {
                        let col = crate::theme::rgb(rgb[0], rgb[1], rgb[2]);
                        if ui.add_sized([20.0, 18.0], egui::Button::new("").fill(col)).on_hover_text(*name).clicked() {
                            f.rgb = *rgb;
                        }
                    }
                });
                ui.add_space(crate::theme::metrics().space_s);
                ui.horizontal(|ui| {
                    ok = ui.button("OK").clicked();
                    reset_track = ui.button("Track Color").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
            if ok || reset_track {
                self.checkpoint();
                let next_col = if reset_track { None } else { Some(f.rgb) };
                if let Some(m) = self.mt.as_mut() {
                    for c in &f.clips {
                        if let Some(cl) = m.session.find_clip_mut(*c) {
                            cl.color = next_col;
                        }
                    }
                }
                self.drop_checkpoint_if_unchanged();
            } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.clip_color = Some(f);
            }
        }
        if let Some(mut f) = self.inline_rename.take() {
            let (mut keep, mut commit, mut cancel) = (true, false, false);
            egui::Window::new("Rename Clip").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
                let ed = ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(crate::theme::metrics().marker_name_width));
                if f.focus {
                    ed.request_focus();
                    f.focus = false;
                }
                if ed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    commit = true;
                }
                ui.horizontal(|ui| {
                    commit |= ui.button("OK").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
            if commit {
                let trimmed = f.name.trim().to_string();
                if !trimmed.is_empty() {
                    self.checkpoint();
                    if let Some(m) = self.mt.as_mut()
                        && let Some(cl) = m.session.find_clip_mut(f.clip)
                    {
                        cl.name = trimmed;
                    }
                    self.drop_checkpoint_if_unchanged();
                }
            } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.inline_rename = Some(f);
            }
        }
        if let Some(mut f) = self.inline_gain.take() {
            let (mut keep, mut close) = (true, false);
            egui::Window::new("Clip Gain").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
                let prev = f.gain_db;
                ui.horizontal(|ui| {
                    ui.add(egui::Slider::new(&mut f.gain_db, -60.0..=24.0).suffix(" dB").fixed_decimals(1));
                    if ui.small_button("0 dB").clicked() {
                        f.gain_db = 0.0;
                    }
                });
                if (f.gain_db - prev).abs() > 1e-4 {
                    if !f.checkpointed {
                        self.checkpoint();
                        f.checkpointed = true;
                    }
                    if let Some(m) = self.mt.as_mut() {
                        for cid in &f.clips {
                            if let Some(cl) = m.session.find_clip_mut(*cid) {
                                cl.gain_db = f.gain_db;
                            }
                        }
                    }
                }
                ui.horizontal(|ui| {
                    close = ui.button("Done").clicked();
                });
            });
            if keep && !close && !ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
                self.inline_gain = Some(f);
            } else if f.checkpointed {
                self.drop_checkpoint_if_unchanged();
            }
        }
    }
}
