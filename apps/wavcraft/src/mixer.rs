//! The Mixer panel (roadmap C152): a channel strip per track and a master strip, built on
//! SoundCraft's crates. The strip state is `soundcraft_model::Mixer` (fader in dB, pan, mute,
//! solo), the fader taper is the model's `fader_pos_to_db` / `fader_db_to_pos`, the pan law is
//! `soundcraft_dsp::pan` and the meters are the mix engine's `StripMeter`s.
//!
//! The panel owns no session: every call is given the multitrack session's `Session` (f113), one
//! strip per audio track plus the master, so a fader, pan, mute or solo writes the session model
//! itself and a track added or removed there shows up here on the next frame.

use crate::theme;
use std::collections::HashMap;

use soundcraft_dsp::pan::PanLaw;
use soundcraft_mix::MixEngine;
use soundcraft_model::{ChannelFormat, Route, Session, TrackId, TrackKind, fader_db_to_pos, fader_pos_to_db};

/// Frames rendered for one meter reading.
const BLOCK: usize = 1024;
/// Below this a fader reads "-inf" and a meter is empty.
pub const FLOOR_DB: f32 = -60.0;
/// Where the control channel measures (a steady stretch of the tones).
const MEASURE_AT: i64 = 9_600;

/// One strip's settings as the control channel and the tests see them.
#[derive(Debug, Clone, PartialEq)]
pub struct StripState {
    pub name: String,
    pub volume_db: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    /// Not silenced by a mute, or by another track's solo.
    pub audible: bool,
    /// Peak of the strip's loudest channel, dB (floor at `-144`).
    pub peak_db: f32,
}

/// What `MIXER set` changes; `None` leaves a setting alone.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SetCmd {
    pub vol: Option<f32>,
    pub pan: Option<f32>,
    pub mute: Option<bool>,
    pub solo: Option<bool>,
}

/// Parse the `vol=<db> pan=<p> mute=0|1 solo=0|1` words of `MIXER set <track> ...`.
pub fn parse_set(words: &[&str]) -> Result<SetCmd, String> {
    let mut cmd = SetCmd::default();
    if words.is_empty() {
        return Err("nothing to set: vol=<db> pan=<p> mute=0|1 solo=0|1".into());
    }
    for w in words {
        let (k, v) = w.split_once('=').ok_or_else(|| format!("{w}: expected key=value"))?;
        let flag = |v: &str| match v {
            "0" => Ok(false),
            "1" => Ok(true),
            _ => Err(format!("{k}={v}: expected 0 or 1")),
        };
        let num = |v: &str| v.parse::<f32>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("{k}={v}: expected a number"));
        match k {
            "vol" => cmd.vol = Some(num(v)?),
            "pan" => cmd.pan = Some(num(v)?),
            "mute" => cmd.mute = Some(flag(v)?),
            "solo" => cmd.solo = Some(flag(v)?),
            _ => return Err(format!("unknown setting {k}")),
        }
    }
    Ok(cmd)
}

pub fn gain_to_db(g: f32) -> f32 {
    if g <= 1e-7 { -144.0 } else { 20.0 * g.log10() }
}

/// dB text for a fader or a meter: `-inf` at the floor.
pub fn db_text(db: f32) -> String {
    if db <= -143.0 { "-inf".to_string() } else { format!("{db:.1}") }
}

/// The audio tracks of `s` in strip order (the master is separate).
pub fn track_ids(s: &Session) -> Vec<TrackId> {
    s.tracks.iter().filter(|t| t.kind == TrackKind::Audio).map(|t| t.id).collect()
}

/// The session's master track, if it has one (a session made here always does).
pub fn master_id(s: &Session) -> Option<TrackId> {
    s.tracks.iter().find(|t| t.kind == TrackKind::Master).map(|t| t.id)
}

fn any_solo(s: &Session) -> bool {
    s.tracks.iter().any(|t| t.mixer.solo && !t.inactive)
}

/// The mix engine's rule: silent when muted, or when another track is soloed (unless solo-safe).
pub fn audible(s: &Session, id: TrackId) -> bool {
    let Some(t) = s.track(id) else { return false };
    if t.kind == TrackKind::Master {
        return true;
    }
    !(t.mixer.mute || (any_solo(s) && !t.mixer.solo && !t.mixer.solo_safe))
}

/// Apply `cmd` to a strip of `s`; the model clamps what it is given (fader -144..+12 dB, pan -1..1).
pub fn set(s: &mut Session, id: TrackId, cmd: SetCmd) -> Result<(), String> {
    let t = s.track_mut(id).ok_or("no such track")?;
    if let Some(v) = cmd.vol {
        t.mixer.volume_db = v;
    }
    if let Some(p) = cmd.pan {
        // A mono strip has one pan; a stereo strip's pan is a balance both channels carry.
        let n = t.mixer.pan.len().max(1);
        t.mixer.pan = vec![p; n];
    }
    if let Some(m) = cmd.mute {
        t.mixer.mute = m;
    }
    if let Some(v) = cmd.solo {
        t.mixer.solo = v;
    }
    t.mixer.sanitize();
    Ok(())
}

/// Track by 1-based number, or `master`.
pub fn resolve(s: &Session, word: &str) -> Result<TrackId, String> {
    if word.eq_ignore_ascii_case("master") {
        return master_id(s).ok_or_else(|| "this session has no master".to_string());
    }
    let n: usize = word.parse().map_err(|_| format!("{word}: a track number from 1, or master"))?;
    n.checked_sub(1).and_then(|i| track_ids(s).get(i).copied()).ok_or_else(|| format!("no track {n}"))
}

/// Fader position (0..1, the model's taper) of a strip.
pub fn fader_pos(s: &Session, id: TrackId) -> f32 {
    s.track(id).map_or(0.0, |t| fader_db_to_pos(t.mixer.volume_db))
}

/// Move a fader by position through the model's taper.
pub fn set_fader_pos(s: &mut Session, id: TrackId, pos: f32) {
    let _ = set(s, id, SetCmd { vol: Some(fader_pos_to_db(pos)), ..SetCmd::default() });
}

/// The mix engine that meters a session and the last readings. It holds no session.
pub struct MixerModel {
    engine: MixEngine,
    engine_rate: u32,
    pos: i64,
    peaks: HashMap<TrackId, f32>,
    master_peak: f32,
    master: Option<TrackId>,
    pub pan_law: PanLaw,
}

impl Default for MixerModel {
    fn default() -> Self {
        MixerModel::new()
    }
}

impl MixerModel {
    pub fn new() -> MixerModel {
        MixerModel {
            engine: MixEngine::new(48_000.0, BLOCK),
            engine_rate: 48_000,
            pos: 0,
            peaks: HashMap::new(),
            master_peak: 0.0,
            master: None,
            pan_law: PanLaw::Minus3,
        }
    }

    /// Render the next block of the session and read the meters (the panel calls this each frame).
    pub fn step(&mut self, s: &Session) {
        let end = s.content_end();
        if self.pos + BLOCK as i64 >= end {
            self.pos = 0;
        }
        let at = self.pos;
        self.pos += BLOCK as i64;
        self.render_at(s, at);
    }

    /// A steady reading for the control channel: two blocks from a fixed place.
    pub fn measure(&mut self, s: &Session) {
        self.render_at(s, MEASURE_AT);
        self.render_at(s, MEASURE_AT + BLOCK as i64);
    }

    fn render_at(&mut self, s: &Session, at: i64) {
        let rate = s.sample_rate.hz();
        if rate != self.engine_rate {
            self.engine = MixEngine::new(rate as f32, BLOCK);
            self.engine_rate = rate;
        }
        let mut out = vec![vec![0.0f32; BLOCK]; 2];
        self.engine.pan_law = self.pan_law;
        self.engine.render(s, at, BLOCK, &mut out);
        // Only tracks still in the session keep a reading.
        self.peaks = self
            .engine
            .meters
            .iter()
            .filter(|(id, _)| s.track(**id).is_some())
            .map(|(id, m)| (*id, m.peaks.iter().copied().fold(0.0, f32::max)))
            .collect();
        self.master = master_id(s);
        self.master_peak = self.engine.main_meter.peaks.iter().copied().fold(0.0, f32::max);
    }

    /// Peak dB of a strip at the last reading (the master's is the main mix).
    pub fn peak_db(&self, id: TrackId) -> f32 {
        let lin = if Some(id) == self.master { self.master_peak } else { self.peaks.get(&id).copied().unwrap_or(0.0) };
        gain_to_db(lin)
    }

    pub fn strip(&self, s: &Session, id: TrackId) -> Option<StripState> {
        let t = s.track(id)?;
        let pan = t.mixer.pan.first().copied().unwrap_or(0.0);
        Some(StripState {
            name: t.name.clone(),
            volume_db: t.mixer.volume_db,
            pan,
            mute: t.mixer.mute,
            solo: t.mixer.solo,
            audible: audible(s, id),
            peak_db: self.peak_db(id),
        })
    }

    /// `MIXER state`, one line: `OK tracks=<n> any_solo=<0|1> | master ... | t1 ... | t2 ...`.
    pub fn state_line(&mut self, s: &Session) -> String {
        self.measure(s);
        let one = |label: &str, st: &StripState| {
            format!(
                "{label} vol={:.2} pan={:.2} mute={} solo={} audible={} peak={:.1}",
                st.volume_db,
                st.pan,
                u8::from(st.mute),
                u8::from(st.solo),
                u8::from(st.audible),
                st.peak_db
            )
        };
        let ids = track_ids(s);
        let mut line = format!("OK tracks={} any_solo={}", ids.len(), u8::from(any_solo(s)));
        if let Some(st) = master_id(s).and_then(|m| self.strip(s, m)) {
            line.push_str(&format!(" | {}", one("master", &st)));
        }
        for (i, id) in ids.iter().enumerate() {
            if let Some(st) = self.strip(s, *id) {
                line.push_str(&format!(" | {}", one(&format!("t{}", i + 1), &st)));
            }
        }
        line
    }

    /// The control channel's `MIXER <state | set ...>` (what follows the verb); `None` is no session.
    pub fn control(&mut self, rest: &str, session: Option<&mut Session>) -> String {
        let Some(s) = session else { return "ERR MIXER: no multitrack session (SESSION new <name> first)".to_string() };
        let words: Vec<&str> = rest.split_whitespace().collect();
        match words.as_slice() {
            ["state"] => self.state_line(s),
            ["set", track, settings @ ..] => {
                let done = resolve(s, track).and_then(|id| parse_set(settings).and_then(|c| set(s, id, c)));
                match done {
                    Ok(()) => self.state_line(s),
                    Err(e) => format!("ERR MIXER set: {e}"),
                }
            }
            _ => "ERR MIXER state | MIXER set <track|master> vol=<db> pan=<p> mute=0|1 solo=0|1".to_string(),
        }
    }

    /// The panel: full-height vertical mixing console strips per track plus the Master strip.
    pub fn show(&mut self, ui: &mut egui::Ui, session: Option<&mut Session>) {
        let Some(s) = session else {
            ui.label("No multitrack session. Make one with File > New > Multitrack Session; its tracks appear here.");
            return;
        };
        self.step(s);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
        let mut ids = track_ids(s);
        ids.extend(s.tracks.iter().filter(|t| t.kind == TrackKind::Aux).map(|t| t.id));
        ids.extend(master_id(s));
        let avail_h = ui.available_height().max(260.0);
        egui::Frame::NONE.fill(theme::pal().well).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(theme::metrics().space_xs, 0.0);
                ui.horizontal_top(|ui| {
                    for id in ids {
                        self.strip_ui(ui, s, id, avail_h - 10.0);
                    }
                });
            });
        });
    }

    fn strip_ui(&mut self, ui: &mut egui::Ui, sess: &mut Session, id: TrackId, strip_h: f32) {
        let Some(s) = self.strip(sess, id) else { return };
        let is_master = Some(id) == master_id(sess);
        let is_bus = sess.track(id).is_some_and(|t| t.kind == TrackKind::Aux);
        let [tr, tg, tb] = sess.track(id).map_or([80, 140, 200], |t| t.color);
        let track_col = if is_master { theme::pal().accent } else { theme::rgb(tr, tg, tb) };
        let armed = sess.track(id).is_some_and(|t| t.mixer.record_arm);
        let in_label = if is_master {
            "In: Mix".to_string()
        } else if is_bus {
            "In: Bus".to_string()
        } else {
            "In: None".to_string()
        };
        let out_label = if is_master {
            "Out: Main".to_string()
        } else {
            match sess.track(id).map(|t| &t.mixer.output) {
                Some(Route::Bus(bid)) => format!("Out: {}", sess.bus(*bid).map_or("Bus", |b| b.name.as_str())),
                _ => "Out: Mix".to_string(),
            }
        };
        let strip_w = 92.0;

        egui::Frame::NONE
            .fill(if is_master { theme::pal().track_header_idle } else { theme::pal().track_header })
            .stroke(egui::Stroke::new(1.0, theme::pal().well))
            .inner_margin(egui::Margin::symmetric(6, 5))
            .show(ui, |ui| {
                ui.set_width(strip_w);
                ui.set_min_height(strip_h);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(theme::metrics().space_3, theme::metrics().space_s);
                    // Top I/O routing badges.
                    egui::Frame::NONE.fill(theme::pal().well).inner_margin(egui::Margin::symmetric(4, 2)).show(ui, |ui| {
                        ui.set_width(strip_w - 8.0);
                        ui.add(egui::Label::new(egui::RichText::new(&in_label).small().weak()).truncate());
                    });
                    egui::Frame::NONE.fill(theme::pal().well).inner_margin(egui::Margin::symmetric(4, 2)).show(ui, |ui| {
                        ui.set_width(strip_w - 8.0);
                        ui.add(egui::Label::new(egui::RichText::new(&out_label).small().color(theme::pal().text)).truncate());
                    });
                    ui.separator();

                    // Pan control (in accent color) & automation mode.
                    if !is_master {
                        let mut pan =
                            sess.track(id).map_or(0.0, |t| if t.mixer.pan.len() >= 2 { (t.mixer.pan[0] + t.mixer.pan[1]) * 0.5 } else { s.pan });
                        let pan_txt = if pan.abs() < 0.01 {
                            "C".to_string()
                        } else if pan < 0.0 {
                            format!("L{:.0}", -pan * 100.0)
                        } else {
                            format!("R{:.0}", pan * 100.0)
                        };
                        ui.horizontal(|ui| {
                            ui.weak("Pan");
                            let dv = ui.add(egui::DragValue::new(&mut pan).speed(0.02).range(-1.0..=1.0).custom_formatter(|_, _| pan_txt.clone()));
                            if dv.changed()
                                && let Some(tr) = sess.track_mut(id)
                            {
                                tr.mixer.pan = match tr.format {
                                    ChannelFormat::Stereo => {
                                        if pan < 0.0 {
                                            vec![-1.0, (1.0 + 2.0 * pan).clamp(-1.0, 1.0)]
                                        } else {
                                            vec![(-1.0 + 2.0 * pan).clamp(-1.0, 1.0), 1.0]
                                        }
                                    }
                                    _ => vec![pan.clamp(-1.0, 1.0); tr.mixer.pan.len().max(1)],
                                };
                            }
                            if dv.double_clicked()
                                && let Some(tr) = sess.track_mut(id)
                            {
                                tr.mixer.pan = match tr.format {
                                    ChannelFormat::Stereo => vec![-1.0, 1.0],
                                    _ => vec![0.0; tr.mixer.pan.len().max(1)],
                                };
                            }
                        });
                    } else {
                        ui.weak("Master");
                    }

                    // M / S / R square buttons (green M, amber S, red R).
                    ui.horizontal(|ui| {
                        let m_fill = if s.mute { theme::pal().ok } else { theme::pal().button_off };
                        let m_fg = if s.mute { theme::pal().white } else { theme::pal().text_dim };
                        if ui
                            .add_sized([22.0, 20.0], egui::Button::new(egui::RichText::new("M").small().color(m_fg)).fill(m_fill))
                            .on_hover_text("Mute")
                            .clicked()
                        {
                            let _ = set(sess, id, SetCmd { mute: Some(!s.mute), ..SetCmd::default() });
                        }
                        if !is_master {
                            let s_fill = if s.solo { theme::pal().caution } else { theme::pal().button_off };
                            let s_fg = if s.solo { theme::pal().black } else { theme::pal().text_dim };
                            if ui
                                .add_sized([22.0, 20.0], egui::Button::new(egui::RichText::new("S").small().color(s_fg)).fill(s_fill))
                                .on_hover_text("Solo")
                                .clicked()
                            {
                                let _ = set(sess, id, SetCmd { solo: Some(!s.solo), ..SetCmd::default() });
                            }
                            let r_fill = if armed { theme::pal().alert } else { theme::pal().button_off };
                            let r_fg = if armed { theme::pal().white } else { theme::pal().text_dim };
                            if ui
                                .add_sized([22.0, 20.0], egui::Button::new(egui::RichText::new("R").small().color(r_fg)).fill(r_fill))
                                .on_hover_text("Arm for recording")
                                .clicked()
                                && let Some(tr) = sess.track_mut(id)
                            {
                                tr.mixer.record_arm = !armed;
                            }
                        }
                    });
                    ui.separator();

                    // Tall console fader + vertical peak meter with dB scale.
                    let fader_h = (strip_h - 196.0).clamp(140.0, 560.0);
                    ui.horizontal(|ui| {
                        let mut pos = fader_pos(sess, id);
                        let (f_changed, f_reset) = console_fader_ui(ui, &mut pos, fader_h, track_col);
                        if f_reset {
                            let _ = set(sess, id, SetCmd { vol: Some(0.0), ..SetCmd::default() });
                        } else if f_changed {
                            set_fader_pos(sess, id, pos);
                        }
                        meter_ui(ui, s.peak_db, s.audible, fader_h);
                    });

                    // Numeric dB readout in accent color + track name + bottom track color stripe.
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new(format!("{} dB", db_text(s.volume_db))).monospace().small().color(theme::pal().accent));
                        let title = if is_master { "Mix" } else { s.name.as_str() };
                        ui.add(egui::Label::new(egui::RichText::new(title).strong()).truncate());
                    });
                    let (bar, _) = ui.allocate_exact_size(egui::vec2(strip_w, theme::metrics().mixer_colour_bar_height), egui::Sense::hover());
                    ui.painter().rect_filled(bar, 0.0, track_col);
                });
            });
    }
}

/// Custom tall console fader with recessed track slot, dB tick marks, and track-colored cap outline.
fn console_fader_ui(ui: &mut egui::Ui, pos: &mut f32, height: f32, cap_col: egui::Color32) -> (bool, bool) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(theme::metrics().mixer_fader_width, height), egui::Sense::click_and_drag());
    let mut changed = false;
    if (resp.dragged() || resp.clicked())
        && let Some(p) = resp.interact_pointer_pos()
    {
        let usable_top = rect.top() + 12.0;
        let usable_bot = rect.bottom() - 12.0;
        let next = (1.0 - (p.y - usable_top) / (usable_bot - usable_top).max(1.0)).clamp(0.0, 1.0);
        if (next - *pos).abs() > 1e-4 {
            *pos = next;
            changed = true;
        }
    }
    let reset = resp.double_clicked();
    let p = ui.painter();
    let slot_x = rect.center().x + 6.0;
    let slot = egui::Rect::from_min_max(egui::pos2(slot_x - 2.0, rect.top() + 8.0), egui::pos2(slot_x + 2.0, rect.bottom() - 8.0));
    p.rect_filled(slot, 1.0, theme::pal().black);
    // Tick marks along left of fader slot.
    let ticks = [(12.0, "12"), (6.0, "6"), (0.0, "0"), (-6.0, "-6"), (-12.0, "-12"), (-24.0, "-24"), (-48.0, "-48")];
    for (db, lbl) in ticks {
        let f = fader_db_to_pos(db);
        let y = (rect.bottom() - 12.0) - f * (rect.height() - 24.0);
        p.line_segment([egui::pos2(slot.left() - 4.0, y), egui::pos2(slot.left() - 1.0, y)], egui::Stroke::new(1.0, theme::pal().divider));
        p.text(
            egui::pos2(slot.left() - 6.0, y),
            egui::Align2::RIGHT_CENTER,
            lbl,
            egui::FontId::monospace(theme::metrics().text_8_5),
            theme::pal().text_faint,
        );
    }
    // Fader cap: dark body with crisp track-colored outline + center line.
    let cap_y = (rect.bottom() - 12.0) - pos.clamp(0.0, 1.0) * (rect.height() - 24.0);
    let cap = egui::Rect::from_center_size(
        egui::pos2(slot_x, cap_y),
        egui::vec2(theme::metrics().mixer_fader_cap_width, theme::metrics().mixer_fader_cap_height),
    );
    p.rect_filled(cap, 2.0, theme::pal().track_header);
    p.rect_stroke(cap, 2.0, egui::Stroke::new(1.5, cap_col), egui::StrokeKind::Inside);
    p.line_segment(
        [egui::pos2(cap.left() + 3.0, cap.center().y), egui::pos2(cap.right() - 3.0, cap.center().y)],
        egui::Stroke::new(1.0, theme::pal().text),
    );
    (changed, reset)
}

/// A tall vertical peak meter bar from `FLOOR_DB` to +6 dB with dB ticks beside it.
fn meter_ui(ui: &mut egui::Ui, peak_db: f32, audible: bool, height: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(theme::metrics().mixer_meter_strip_width, height), egui::Sense::hover());
    let bar = egui::Rect::from_min_max(egui::pos2(rect.left() + 2.0, rect.top() + 8.0), egui::pos2(rect.left() + 14.0, rect.bottom() - 8.0));
    let p = ui.painter();
    p.rect_filled(bar, 1.0, theme::pal().black);
    let top = 6.0;
    let frac = ((peak_db.clamp(FLOOR_DB, top) - FLOOR_DB) / (top - FLOOR_DB)).clamp(0.0, 1.0);
    let h = bar.height() * frac;
    let colour = if peak_db > -3.0 {
        theme::pal().alert
    } else if peak_db > -12.0 {
        theme::pal().caution
    } else if audible {
        theme::pal().ok
    } else {
        theme::pal().divider
    };
    let fill = egui::Rect::from_min_max(egui::pos2(bar.left() + 1.0, bar.bottom() - h), egui::pos2(bar.right() - 1.0, bar.bottom()));
    p.rect_filled(fill, 0.0, colour);
    for db in [0.0, -6.0, -12.0, -18.0, -24.0, -36.0, -48.0] {
        let f = ((db - FLOOR_DB) / (top - FLOOR_DB)).clamp(0.0, 1.0);
        let y = bar.bottom() - f * bar.height();
        p.line_segment([egui::pos2(bar.right() + 1.0, y), egui::pos2(bar.right() + 4.0, y)], egui::Stroke::new(1.0, theme::pal().divider));
        p.text(
            egui::pos2(bar.right() + 6.0, y),
            egui::Align2::LEFT_CENTER,
            format!("{db:.0}"),
            egui::FontId::monospace(theme::metrics().text_8_5),
            theme::pal().text_faint,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soundcraft_dsp::pan::gains;
    use soundcraft_model::time::Range;

    use soundcraft_audio_io::AudioBuffer;
    use wavcraft_core::multitrack::Multitrack;
    use wavcraft_core::multitrack::soundcraft_model::BitDepthSetting;

    const RATE: u32 = 48_000;

    /// The mixer over a real multitrack session of `n` mono tracks, a sine each (0.5 amplitude,
    /// different pitches), with the old method names so the tests read the same.
    struct Rig {
        m: MixerModel,
        mt: Multitrack,
    }

    fn tone(hz: f32) -> AudioBuffer {
        let frames = RATE as usize * 4;
        let t: Vec<f32> = (0..frames).map(|k| 0.5 * (std::f32::consts::TAU * hz * k as f32 / RATE as f32).sin()).collect();
        AudioBuffer { sample_rate: RATE, channels: vec![t] }
    }

    fn rig(n: usize) -> Rig {
        let mut mt = Multitrack::new("Mix", RATE, BitDepthSetting::Int24).unwrap();
        for i in 0..n {
            let t = mt.add_track(None, 1).unwrap();
            mt.add_clip_buffer(t, "tone", "tone.wav", tone(220.0 * 2f32.powf(i as f32 / 2.0)), 0.0).unwrap();
        }
        Rig { m: MixerModel::new(), mt }
    }

    impl Rig {
        fn track_ids(&self) -> Vec<TrackId> {
            track_ids(&self.mt.session)
        }
        fn set(&mut self, id: TrackId, c: SetCmd) -> Result<(), String> {
            set(&mut self.mt.session, id, c)
        }
        fn strip(&self, id: TrackId) -> Option<StripState> {
            self.m.strip(&self.mt.session, id)
        }
        fn fader_pos(&self, id: TrackId) -> f32 {
            fader_pos(&self.mt.session, id)
        }
        fn set_fader_pos(&mut self, id: TrackId, p: f32) {
            set_fader_pos(&mut self.mt.session, id, p)
        }
        fn measure(&mut self) {
            self.m.measure(&self.mt.session)
        }
        fn peak_db(&self, id: TrackId) -> f32 {
            self.m.peak_db(id)
        }
        fn audible(&self, id: TrackId) -> bool {
            audible(&self.mt.session, id)
        }
        fn control(&mut self, rest: &str) -> String {
            self.m.control(rest, Some(&mut self.mt.session))
        }
        fn render_main(&self, range: Range) -> Vec<Vec<f32>> {
            soundcraft_mix::render_range(&self.mt.session, range, 512)
        }
    }

    fn model() -> Rig {
        rig(3)
    }

    fn id(m: &Rig, n: usize) -> TrackId {
        m.track_ids()[n]
    }

    #[test]
    fn the_fader_taper_round_trips_through_the_model() {
        let mut m = model();
        let t = id(&m, 0);
        for db in [-96.0, -60.0, -24.0, -12.0, -6.0, 0.0, 3.0, 12.0] {
            m.set(t, SetCmd { vol: Some(db), ..SetCmd::default() }).unwrap();
            let pos = m.fader_pos(t);
            assert!((0.0..=1.0).contains(&pos), "{db} dB gave position {pos}");
            m.set_fader_pos(t, pos);
            let back = m.strip(t).unwrap().volume_db;
            assert!((back - db).abs() < 0.05, "{db} dB -> position {pos} -> {back} dB");
        }
        // Positions go through the model's volume and come back, and rise with the fader.
        let mut last = f32::MIN;
        for i in 0..=100 {
            let pos = i as f32 / 100.0;
            m.set_fader_pos(t, pos);
            let db = m.strip(t).unwrap().volume_db;
            assert!(db >= last, "the taper must not fall: {last} then {db} at {pos}");
            last = db;
            if db > -100.0 {
                assert!((m.fader_pos(t) - pos).abs() < 0.001, "position {pos} -> {db} dB -> {}", m.fader_pos(t));
            }
        }
        // Unity sits at a fixed place, the top at +12 dB, the bottom at -inf.
        m.set_fader_pos(t, 1.0);
        assert_eq!(m.strip(t).unwrap().volume_db, 12.0);
        m.set_fader_pos(t, 0.0);
        assert_eq!(db_text(m.strip(t).unwrap().volume_db), "-inf");
    }

    #[test]
    fn the_model_clamps_a_fader_and_a_pan_out_of_range() {
        let mut m = model();
        let t = id(&m, 1);
        m.set(t, SetCmd { vol: Some(40.0), pan: Some(3.0), ..SetCmd::default() }).unwrap();
        let s = m.strip(t).unwrap();
        assert_eq!((s.volume_db, s.pan), (12.0, 1.0));
    }

    #[test]
    fn the_pan_law_is_the_dsp_laws_and_the_engine_follows_it() {
        // The law itself: centre -3 dB, hard sides full, constant power across the sweep.
        let (l, r) = gains(0.0, PanLaw::Minus3);
        assert!((gain_to_db(l) + 3.01).abs() < 0.05 && (l - r).abs() < 1e-6);
        assert_eq!(gains(-1.0, PanLaw::Minus3), (1.0, 0.0));
        for i in -10..=10 {
            let (l, r) = gains(i as f32 / 10.0, PanLaw::Minus3);
            assert!((l * l + r * r - 1.0).abs() < 0.01, "pan {i}: {l} {r}");
        }
        // Through the model: pan a track hard left and the left channel carries the tone alone.
        let mut m = model();
        let t = id(&m, 0);
        for (pan, want_l, want_r) in [(-1.0, true, false), (1.0, false, true), (0.0, true, true)] {
            m.set(t, SetCmd { pan: Some(pan), ..SetCmd::default() }).unwrap();
            for other in [id(&m, 1), id(&m, 2)] {
                m.set(other, SetCmd { mute: Some(true), ..SetCmd::default() }).unwrap();
            }
            let out = m.render_main(Range::new(9_600, 12_000));
            let peak = |c: &Vec<f32>| c.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert_eq!(peak(&out[0]) > 0.1, want_l, "pan {pan}: left {}", peak(&out[0]));
            assert_eq!(peak(&out[1]) > 0.1, want_r, "pan {pan}: right {}", peak(&out[1]));
        }
        // Centre: the tone (0.5) is 3 dB down on each side.
        m.set(t, SetCmd { pan: Some(0.0), ..SetCmd::default() }).unwrap();
        let out = m.render_main(Range::new(9_600, 12_000));
        let peak = out[0].iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!((gain_to_db(peak) - (gain_to_db(0.5) - 3.01)).abs() < 0.3, "centre peak {} dB", gain_to_db(peak));
    }

    #[test]
    fn the_meter_follows_the_fader_and_the_pan() {
        let mut m = model();
        let t = id(&m, 0);
        m.set(t, SetCmd { vol: Some(0.0), pan: Some(-1.0), ..SetCmd::default() }).unwrap();
        m.measure();
        let full = m.peak_db(t);
        assert!((full - gain_to_db(0.5)).abs() < 0.5, "unity, hard left: {full} dB");
        m.set(t, SetCmd { vol: Some(-12.0), ..SetCmd::default() }).unwrap();
        m.measure();
        let down = m.peak_db(t);
        assert!((full - down - 12.0).abs() < 0.5, "12 dB down: {full} -> {down}");
    }

    #[test]
    fn mute_silences_a_strip_and_the_meter() {
        let mut m = model();
        let (a, b) = (id(&m, 0), id(&m, 1));
        m.measure();
        assert!(m.audible(a) && m.peak_db(a) > -20.0);
        m.set(a, SetCmd { mute: Some(true), ..SetCmd::default() }).unwrap();
        m.measure();
        assert!(!m.audible(a));
        assert!(m.peak_db(a) < -100.0, "muted strip still reads {} dB", m.peak_db(a));
        assert!(m.audible(b) && m.peak_db(b) > -20.0, "the others play on");
        m.set(a, SetCmd { mute: Some(false), ..SetCmd::default() }).unwrap();
        assert!(m.audible(a));
    }

    #[test]
    fn solo_silences_the_others_and_several_solos_stack() {
        let mut m = model();
        let (a, b, c) = (id(&m, 0), id(&m, 1), id(&m, 2));
        m.set(b, SetCmd { solo: Some(true), ..SetCmd::default() }).unwrap();
        assert_eq!((m.audible(a), m.audible(b), m.audible(c)), (false, true, false));
        m.measure();
        assert!(m.peak_db(a) < -100.0 && m.peak_db(c) < -100.0 && m.peak_db(b) > -20.0);
        m.set(c, SetCmd { solo: Some(true), ..SetCmd::default() }).unwrap();
        assert_eq!((m.audible(a), m.audible(b), m.audible(c)), (false, true, true));
        // Mute beats solo: a soloed, muted strip is silent.
        m.set(b, SetCmd { mute: Some(true), ..SetCmd::default() }).unwrap();
        assert!(!m.audible(b));
        // Clearing every solo brings the rest back.
        for t in [b, c] {
            m.set(t, SetCmd { solo: Some(false), mute: Some(false), ..SetCmd::default() }).unwrap();
        }
        assert!(m.audible(a) && m.audible(b) && m.audible(c));
        // The rule agrees with what the engine renders: only the soloed track is in the mix.
        m.set(a, SetCmd { solo: Some(true), ..SetCmd::default() }).unwrap();
        m.set(a, SetCmd { pan: Some(-1.0), ..SetCmd::default() }).unwrap();
        let out = m.render_main(Range::new(9_600, 12_000));
        let rms = |c: &Vec<f32>| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt();
        assert!((rms(&out[0]) - 0.5 / 2f32.sqrt()).abs() < 0.02, "only track 1 should sound: {}", rms(&out[0]));
    }

    #[test]
    fn control_lines_parse_and_apply() {
        assert_eq!(
            parse_set(&["vol=-6", "pan=0.5", "mute=1", "solo=0"]).unwrap(),
            SetCmd { vol: Some(-6.0), pan: Some(0.5), mute: Some(true), solo: Some(false) }
        );
        assert!(parse_set(&[]).is_err());
        assert!(parse_set(&["mute=2"]).is_err());
        assert!(parse_set(&["vol=loud"]).is_err());
        assert!(parse_set(&["vol=NaN"]).is_err());
        assert!(parse_set(&["colour=red"]).is_err());
        let mut m = model();
        let ok = m.control("set 2 vol=-6 pan=-0.5 mute=1");
        assert!(ok.starts_with("OK tracks=3"), "{ok}");
        let t2 = ok.split(" | ").find(|p| p.starts_with("t2 ")).unwrap();
        assert!(t2.contains("vol=-6.00") && t2.contains("pan=-0.50") && t2.contains("mute=1") && t2.contains("audible=0"), "{t2}");
        assert!(m.control("set 9 vol=0").starts_with("ERR"));
        assert!(m.control("set master vol=-3").starts_with("OK"));
        assert!(m.control("nonsense").starts_with("ERR"));
        assert!(m.control("state").contains("| master vol=-3.00"));
    }

    #[test]
    fn strips_follow_the_session() {
        let mut r = rig(2);
        assert_eq!(r.track_ids().len(), 2);
        assert!(r.control("state").starts_with("OK tracks=2"));
        assert!(r.control("state").contains("| master "), "the session has a master strip");
        // A track added to the session is a new strip; one removed is gone.
        let t3 = r.mt.add_track(Some("Vox"), 2).unwrap();
        assert!(r.control("state").starts_with("OK tracks=3"));
        assert_eq!(r.m.strip(&r.mt.session, t3).unwrap().name, "Vox");
        let first = id(&r, 0);
        r.mt.remove_track(first).unwrap();
        let line = r.control("state");
        assert!(line.starts_with("OK tracks=2"), "{line}");
        assert!(r.control("set 3 vol=0").starts_with("ERR"), "the removed strip's number is gone");
        assert_eq!(r.strip(first), None);
        // Strips are in session order, and the master strip is not a track.
        assert_eq!(r.m.strip(&r.mt.session, id(&r, 0)).unwrap().name, "Audio 2");
    }

    #[test]
    fn a_fader_change_is_in_the_session_state() {
        let mut r = rig(2);
        let t2 = id(&r, 1);
        r.set_fader_pos(t2, fader_db_to_pos(-6.0));
        r.control("set 2 pan=0.5 mute=1");
        let state: serde_json::Value = serde_json::from_str(&r.mt.state_json()).unwrap();
        let t = &state["tracks"][1];
        assert!((t["volume_db"].as_f64().unwrap() + 6.0).abs() < 0.05, "{t}");
        assert_eq!((t["mute"].as_bool(), t["pan"].as_f64()), (Some(true), Some(0.5)));
        // And the other way: the session's own edit shows on the strip.
        r.mt.set_volume_db(t2, -20.0).unwrap();
        assert_eq!(r.strip(t2).unwrap().volume_db, -20.0);
        // Without a session the verb says so.
        assert!(MixerModel::new().control("state", None).starts_with("ERR MIXER: no multitrack session"));
    }
}
