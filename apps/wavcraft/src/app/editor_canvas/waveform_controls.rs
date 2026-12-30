//! Per-lane channel label chips and amplitude-ruler channel toggle buttons.

use crate::app::*;

impl WaveApp {
    /// Handle the per-lane channel label chip click and return paint metadata when visible.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn editor_lane_chip(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        ec: &EditorCtx,
        l: Rect,
        ch: usize,
        editing: wavcraft_core::ChannelMask,
        fallback: &[String],
    ) -> Option<(Rect, bool, String)> {
        let name = ec.chnames.get(ch).filter(|n| !n.is_empty());
        if ec.channels > 1 {
            let chip = Rect::from_min_size(
                pos2(l.left() + theme::metrics().space_xs, l.top() + theme::metrics().line_width),
                vec2(theme::metrics().channel_chip_width, theme::metrics().channel_chip_height),
            )
            .intersect(l);
            let hit = ui.interact(chip, ui.id().with(("lane-label", ch)), Sense::click());
            if hit.clicked() {
                let multi = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                if let Some(e) = self.editor.as_mut() {
                    let now = e.channels.within(ec.channels);
                    e.channels = if multi {
                        (if now.contains(ch) { now.without(ch) } else { now.with(ch) }).within(ec.channels)
                    } else if now == wavcraft_core::ChannelMask::only(ch) {
                        wavcraft_core::ChannelMask::ALL
                    } else {
                        wavcraft_core::ChannelMask::only(ch)
                    };
                    if e.channels.within(ec.channels) == wavcraft_core::ChannelMask::NONE {
                        e.channels = wavcraft_core::ChannelMask::ALL;
                    }
                }
            }
            Some((chip, editing.contains(ch), chip_label(name.map(String::as_str), &fallback[ch])))
        } else {
            if let Some(name) = name {
                painter.text(
                    pos2(l.left() + 4.0, l.top() + 2.0),
                    egui::Align2::LEFT_TOP,
                    name,
                    egui::FontId::proportional(theme::metrics().text_12),
                    theme::pal().text_dim,
                );
            }
            None
        }
    }

    /// Draw per-channel enable toggle buttons inside the amplitude ruler lane.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn editor_channel_buttons(
        &self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        ec: &EditorCtx,
        ruler_lane: Rect,
        first: usize,
        last: usize,
        editing: wavcraft_core::ChannelMask,
        uniform_wave: bool,
        wave: Color32,
    ) -> Option<usize> {
        let mut toggled = None;
        for ch in first..last {
            let row = (ch - first) as f32;
            let button = Rect::from_min_size(
                pos2(
                    ruler_lane.left() + theme::metrics().space_xs,
                    ruler_lane.top() + theme::metrics().space_xs + row * theme::metrics().control_height,
                ),
                vec2(theme::metrics().channel_button_width, theme::metrics().channel_button_height),
            );
            if button.bottom() > ruler_lane.bottom() {
                continue;
            }
            let on = editing.contains(ch);
            let label = ec.chnames.get(ch).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| (ch + 1).to_string());
            let resp = ui.interact(button, ui.id().with(("channel-button", ch)), Sense::click());
            let [r, g, b] = if uniform_wave { [wave.r(), wave.g(), wave.b()] } else { theme::wave_on(ec.ground, channel_color(ch)) };
            painter.rect_filled(button, 3.0, if on { theme::rgb(r, g, b) } else { theme::pal().button_off });
            painter.text(
                button.center(),
                egui::Align2::CENTER_CENTER,
                &label,
                egui::FontId::monospace(theme::metrics().text_10),
                if on { theme::pal().black } else { theme::pal().text_dim },
            );
            if resp.on_hover_text(format!("Channel {label}: {} for edits (click to toggle)", if on { "on" } else { "off" })).clicked() {
                toggled = Some(ch);
            }
        }
        toggled
    }
}
