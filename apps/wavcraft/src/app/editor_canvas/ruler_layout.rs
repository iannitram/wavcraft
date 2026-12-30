//! Time ruler, marker flags, spectral divider, and hover layout tracking.

use crate::app::*;

impl WaveApp {
    /// Draw the time ruler, markers, and spectral divider, returning `(divider, wave_area, spectrum_area)`.
    pub(in crate::app) fn editor_ruler_and_divider(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        response: &egui::Response,
        ec: &EditorCtx,
    ) -> (spectral::widgets::Divider, Option<Rect>, Option<Rect>) {
        let ruler = ec.ruler_rect;
        let body = ec.body;
        let shown = self.editor.as_ref().map(|e| self.markers_ui.shown(e.history.current().markers(), ec.frames as u64));
        let names = shown.as_ref().map(|m| ruler_labels::marker_name_spans(painter, ruler, &self.view, m)).unwrap_or_default();
        draw_ruler(painter, ruler, &self.view, ec.rate, self.time_format, &self.tempo, &names);
        if let Some(shown) = shown {
            draw_markers(painter, ruler, &self.view, &shown, &self.markers_ui.pick.ids);
            if response.hover_pos().is_some_and(|p| self.markers_ui.handle_at(&shown, &self.view, ruler, p).is_some()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
        }
        let mut show_spec = self.panels.is_shown("spectral");
        let mut split_pct = self.settings.spec_split_pct;
        let dividable = self.editor_shows("waveform") && self.face == settings::Face::Studio;
        let mut divider = spectral::divider(ui, body, dividable, &mut show_spec, &mut split_pct);
        if show_spec != self.panels.is_shown("spectral") {
            self.panels.set("spectral", show_spec);
            self.spectral_dirty = true;
        }
        self.settings.spec_split_pct = split_pct;
        self.spectral_dirty |= divider.changed;
        let split_fraction = self.settings.spec_split_pct as f32 / 100.0;
        let split = body.top() + body.height() * split_fraction;
        if self.editor_shows("waveform") && self.editor_shows("spectral") {
            divider.y = split;
        }
        let (wave_area, spectrum_area) = match (self.editor_shows("waveform"), self.editor_shows("spectral")) {
            (true, true) => {
                (Some(Rect::from_min_max(body.min, pos2(body.right(), split))), Some(Rect::from_min_max(pos2(body.left(), split), body.max)))
            }
            (true, false) => (Some(body), None),
            (false, true) => (None, Some(body)),
            (false, false) => (None, None),
        };
        self.editor_layout = Some(EditorLayout {
            width: ec.width,
            height: ec.rect.height(),
            ruler_height: theme::metrics().ruler_height,
            show_waveform: self.editor_shows("waveform"),
            show_spectrum: self.editor_shows("spectral"),
            channels: ec.channels,
            split_fraction,
            layered: self.settings.channel_layout == ChannelLayout::Layered,
            amp_zoom: self.amp_zoom.get(),
        });
        self.pointer = response.hover_pos().and_then(|p| {
            let layout = self.editor_layout?;
            Readout::at(&layout, &self.view, &self.params, ec.rate, ec.frames, p.x - ec.rect.left(), p.y - ec.rect.top())
        });
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
            if wave_area.is_some_and(|a| a.contains(pos)) {
                self.hover_next = Some("waveform");
            } else if spectrum_area.is_some_and(|a| a.contains(pos)) {
                self.hover_next = Some("spectral");
            } else if ec.rect.contains(pos) {
                self.hover_next = Some(panels::EDITOR);
            }
        }
        (divider, wave_area, spectrum_area)
    }
}
