//! Startup view, look/theme, crossfade, and snap preferences.

use crate::app::*;

impl WaveApp {
    /// Apply the configured `startup_view` when the interactive window launches with no file argument.
    pub fn apply_startup_view(&mut self) {
        if self.doc.is_none()
            && self.opening.is_none()
            && self.settings.startup_view == settings::StartupView::Multitrack
            && v1::offered(Feature::Multitrack)
        {
            self.mtv.ensure_session();
            self.mtv.show = true;
        }
    }

    /// Give egui the theme, accent, brightness and control scale from the preferences (only when
    /// they changed, or when the system theme changed while the preference is "system").
    pub(in crate::app) fn apply_look(&mut self, ctx: &egui::Context) {
        let green = self.settings.ui_accent == settings::UiAccent::Green;
        theme::set_green_accent(green);
        let set = show_theme_set(self.settings.theme, ctx);
        let large = self.settings.large_controls;
        theme::set_large(large);
        let key = (set, green, milli(self.settings.ui_brightness), milli(self.settings.ui_contrast), large);
        self.dark = set.is_dark_chrome();
        self.brightness = self.settings.ui_brightness;
        self.contrast = self.settings.ui_contrast;
        let pal = (self.settings.spec_palette, key.2, key.3);
        if self.applied_palette != Some(pal) {
            self.applied_palette = Some(pal);
            self.renderer = Renderer::new(ctx, palette(pal.0, self.brightness, self.contrast));
            self.spectrum = None;
        }
        if self.applied_look == Some(key) {
            return;
        }
        self.applied_look = Some(key);
        let (b, k) = (self.brightness, self.contrast);
        let tint = |c: Color32| contrast(brighten(c, b), k);
        ctx.set_theme(if set.is_dark_chrome() { egui::Theme::Dark } else { egui::Theme::Light });
        let mut v = theme::visuals_for_accent(set, green);
        for c in [&mut v.panel_fill, &mut v.window_fill, &mut v.extreme_bg_color, &mut v.faint_bg_color, &mut v.code_bg_color] {
            *c = tint(*c);
        }
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.bg_fill = tint(w.bg_fill);
            w.weak_bg_fill = tint(w.weak_bg_fill);
        }
        ctx.set_visuals(v);
        let h = theme::metrics().control_height;
        ctx.all_styles_mut(|s| {
            let base = egui::Spacing::default().interact_size;
            s.spacing.interact_size = if large { vec2(base.x.max(h), h) } else { base };
        });
    }

    /// Give the open file's editor the crossfade lengths from the preferences.
    pub(in crate::app) fn apply_crossfades(&mut self) {
        let (cut_join, edge) = self.settings.crossfades();
        if let Some(e) = self.editor.as_mut() {
            e.crossfades = wavcraft_core::doc::edit::Crossfades { cut_join, edge };
        }
    }

    /// Give the open file's editor the snapping switches the owner left (they last from file to
    /// file and run to run).
    pub(in crate::app) fn apply_snap(&mut self) {
        let snap = self.settings.snap;
        if let Some(e) = self.editor.as_mut() {
            e.snap = snap;
        }
    }

    /// Snapping's switches changed: remember them for the next file and the next run.
    pub(in crate::app) fn keep_snap(&mut self, snap: SnapSettings) {
        if snap == self.settings.snap {
            return;
        }
        self.settings.snap = snap;
        if let Err(e) = self.save_settings() {
            log::warn!(target: "wavcraft", "{e}");
        }
    }

    /// Flip a snapping switch from a menu or key (works with no file open too).
    pub(in crate::app) fn toggle_snap_menu(&mut self, id: ActionId) {
        let mut snap = self.settings.snap;
        self.notice = actions::toggle_snap(&mut snap, id);
        if let Some(e) = self.editor.as_mut() {
            e.snap = snap;
        }
        self.keep_snap(snap);
    }
}
