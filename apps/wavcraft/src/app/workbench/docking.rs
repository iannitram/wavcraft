//! Floating/docking panel menus, drag handling, time format, and snapping helper.

use crate::app::*;

impl WaveApp {
    /// Float a panel, or with `group` every tab of its zone, near the top left of the main window.
    pub(in crate::app) fn float_panel(&mut self, ctx: &egui::Context, id: &str, group: bool) {
        let origin = ctx.input(|i| i.viewport().outer_rect).map_or([120.0, 120.0], |r| [r.min.x + 80.0, r.min.y + 100.0]);
        let ids: Vec<String> = match (group, self.layout.zone_of(id)) {
            (true, Some(z)) => self.layout.visible(z, &self.panels).into_iter().map(String::from).collect(),
            _ => vec![id.to_string()],
        };
        let screen = self.window_size(ctx).1;
        for (n, id) in ids.iter().enumerate() {
            let off = n as f32 * 28.0;
            let size = float_size(id, panel_body_width(id), screen);
            self.layout.float(id, Some(([origin[0] + off, origin[1] + off], size))).ok();
        }
        self.save_panels();
    }

    /// The right-click menu of a docked panel's tab.
    pub(in crate::app) fn panel_menu(&mut self, ui: &mut egui::Ui, id: &str) {
        let here = self.layout.zone_of(id);
        for zone in panels::ZONES {
            if Some(zone) != here && ui.button(tr(&format!("menu.panel.move_{}", zone.name()))).clicked() {
                self.layout.move_to(id, zone, None).ok();
                self.save_panels();
                ui.close();
            }
        }
        if self.layout.is_floating(id) {
            if ui.button("Dock").clicked() {
                self.layout.dock(id, None).ok();
                self.save_panels();
                ui.close();
            }
        } else {
            if ui.button(tr("menu.panel.undock")).clicked() {
                self.float_panel(ui.ctx(), id, false);
                ui.close();
            }
            if ui.button(tr("menu.panel.undock_frame")).clicked() {
                self.float_panel(ui.ctx(), id, true);
                ui.close();
            }
        }
        // The same words as the panel's own menu: Restore while this panel fills the window.
        let maximized = self.layout.maximized(&self.panels) == Some(id);
        let label = panels::menu(id, maximized).into_iter().find(|i| i.id == "maximize").map_or("Maximize", |i| i.label);
        let keys = self.keymap.menu_text(Command::Action(ActionId::WindowMaximizePanel), cfg!(target_os = "macos"));
        if ui.add(egui::Button::new(label).shortcut_text(keys)).clicked() {
            self.layout.toggle_maximize(id);
            ui.close();
        }
        if ui.button("Close").clicked() {
            self.close_panel(id);
            ui.close();
        }
    }

    /// While a tab is dragged: where it would land (a tab, a zone, or an edge of the window),
    /// shown as a highlight; letting go moves it there.
    pub(in crate::app) fn dock_drag(&mut self, ctx: &egui::Context) {
        let Some(payload) = egui::DragAndDrop::payload::<String>(ctx) else { return };
        let id: String = (*payload).clone();
        let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) else { return };
        let window = ctx.content_rect();
        let edge = |zone: DockSide| match zone {
            DockSide::Left => Rect::from_min_max(window.min, pos2(window.left() + window.width() * 0.2, window.bottom())),
            DockSide::Right => Rect::from_min_max(pos2(window.right() - window.width() * 0.2, window.top()), window.max),
            _ => Rect::from_min_max(pos2(window.left(), window.bottom() - window.height() * 0.25), window.max),
        };
        let mut target: Option<(DockSide, Option<usize>, Rect)> = None;
        if let Some((tab, rect)) = self.tab_rects.iter().find(|(_, r)| r.contains(pos))
            && let Some((zone, index)) = self.layout.position(tab)
        {
            target = Some((zone, Some(index), *rect));
        } else if let Some((zone, rect)) = self.zone_rects.iter().find(|(_, r)| r.contains(pos)) {
            target = Some((*zone, None, *rect));
        } else if let Some(zone) = [DockSide::Left, DockSide::Right, DockSide::Bottom].into_iter().find(|z| edge(*z).contains(pos)) {
            target = Some((zone, None, edge(zone)));
        }
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some((_, _, rect)) = target {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("dock-drop")));
            painter.rect_filled(rect, 2.0, theme::pal().accent.gamma_multiply(0.35));
            painter.rect_stroke(rect, 2.0, Stroke::new(1.5, theme::pal().accent), egui::StrokeKind::Inside);
        }
        if ctx.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(ctx);
            if let Some((zone, index, _)) = target
                && self.layout.move_to(&id, zone, index).is_ok()
            {
                self.save_panels();
            }
        } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
            egui::DragAndDrop::clear_payload(ctx);
        }
    }

    /// View › Time Display: use `fmt` for the ruler, the status bar and the panels, and keep it.
    pub(in crate::app) fn set_time_format(&mut self, fmt: TimeFormat) {
        self.time_format = fmt;
        self.panel_edit = None;
        self.settings.time_display = fmt;
        if let TimeFormat::Custom(n) = fmt {
            self.settings.custom_fps = n;
        }
        if let Some(file) = &self.settings_path
            && let Err(e) = self.settings.save(file)
        {
            log::warn!(target: "wavcraft", "could not save the time display to {}: {e}", file.display());
        }
    }

    /// `frame` pulled to the nearest snap target (Snapping; f09, f49): the ruler's ticks in the
    /// current time display, the listed `targets` and zero crossings, as the switches say.
    pub(in crate::app) fn snap_at(&self, editor: &Editor, frame: u64, frames_per_px: f64, targets: &[u64]) -> u64 {
        let rate = editor.history.current().sample_rate();
        let seconds_per_px = frames_per_px / f64::from(rate.max(1));
        let major = self.time_format.tick_step_with(seconds_per_px * wavcraft_core::snap::MAJOR_TICK_PX, rate, &self.tempo);
        let minor = major / f64::from(self.time_format.subdivisions_with(major, rate, &self.tempo).max(1));
        editor.snap_with(frame, frames_per_px, targets, Some((major, minor)))
    }
}
