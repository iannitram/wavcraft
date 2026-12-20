use egui::Ui;
use soundcraft_dsp::PluginInfo;
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{ClipId, TrackId};
use wavcraft_core::rack::RackConfig;

use crate::theme;

/// Which target the Multitrack Effects Rack operates on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MtRackMode {
    #[default]
    Track,
    Clip,
}

/// Floating parameter editor open for one real-time Track Insert slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertEditor {
    pub track: TrackId,
    pub slot: usize,
}

/// Actions the Multitrack Effects Rack asks `MtView` / `WaveApp` to carry out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MtRackAction {
    TogglePlay,
    ApplyClipRack,
    EditClipSlot(usize),
}

/// UI state for the Multitrack Track / Clip Effects Rack.
pub struct MtRackState {
    pub mode: MtRackMode,
    pub clip_rack: RackConfig,
    pub open_insert: Option<InsertEditor>,
    pub note: String,
    pub actions: Vec<MtRackAction>,
}

impl Default for MtRackState {
    fn default() -> Self {
        Self { mode: MtRackMode::Track, clip_rack: RackConfig::new(), open_insert: None, note: String::new(), actions: Vec::new() }
    }
}

/// Curated real-time built-in `soundcraft-dsp` plugins suitable for Track Inserts (excludes instruments/generators).
pub(super) fn track_plugins() -> Vec<&'static PluginInfo> {
    soundcraft_dsp::plugins().iter().copied().filter(|p| !p.is_instrument && !soundcraft_dsp::is_generator(p.id)).collect()
}

/// Count active (non-bypassed) track inserts on `track`.
pub fn active_insert_summary(mt: &Multitrack, track: TrackId) -> (usize, Option<String>) {
    let Some(t) = mt.session.track(track) else { return (0, None) };
    let mut count = 0usize;
    let mut first = None;
    for ins in t.mixer.inserts.iter().flatten() {
        if ins.active && !ins.bypass {
            count += 1;
            if first.is_none() {
                let label = soundcraft_dsp::plugin_info(&ins.plugin).map_or(ins.plugin.as_str(), |p| p.name);
                first = Some(label.to_string());
            }
        }
    }
    (count, first)
}

impl MtRackState {
    /// Draw the Multitrack Effects Rack inside the left-bottom sidebar (or Standard right dock).
    /// Returns `true` if a track insert was modified (so the caller can record undo & sync playback).
    pub fn show(&mut self, ui: &mut Ui, mt: &mut Multitrack, selected_track: Option<TrackId>, sel_clips: &[ClipId], playing: bool) -> bool {
        let pal = theme::pal();

        // Header: Track Effects | Clip Effects toggle.
        ui.horizontal(|ui| {
            let trk_on = self.mode == MtRackMode::Track;
            let trk_btn = egui::Button::new(egui::RichText::new("Track Effects").small().color(if trk_on { pal.accent } else { pal.text_dim }))
                .fill(if trk_on { pal.well } else { pal.track_header });
            if ui.add(trk_btn).on_hover_text("Real-time effects on the selected track").clicked() {
                self.mode = MtRackMode::Track;
            }
            let clp_on = self.mode == MtRackMode::Clip;
            let clp_btn = egui::Button::new(egui::RichText::new("Clip Effects").small().color(if clp_on { pal.accent } else { pal.text_dim }))
                .fill(if clp_on { pal.well } else { pal.track_header });
            if ui.add(clp_btn).on_hover_text("Apply WavCraft effects directly to the selected clip(s)").clicked() {
                self.mode = MtRackMode::Clip;
            }
        });
        ui.separator();

        let session_edited = match self.mode {
            MtRackMode::Track => {
                let Some(edited) = self.show_track_fx(ui, mt, selected_track, playing) else {
                    return false;
                };
                edited
            }
            MtRackMode::Clip => {
                self.show_clip_fx(ui, mt, sel_clips, playing);
                false
            }
        };

        if !self.note.is_empty() {
            ui.add_space(theme::metrics().space_xs);
            ui.weak(&self.note);
        }
        session_edited
    }
}
