use egui::{Color32, CornerRadius, Stroke};
#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use super::palette::{CHARCOAL, CHARCOAL_GREEN, CLASSIC, DARK, LIGHT, Palette};

/// Which concrete palette set is active (`System` resolves to `Dark` or `Light`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ThemeSet {
    Dark = 0,
    Light = 1,
    Charcoal = 2,
    Classic = 3,
}

impl ThemeSet {
    /// Whether the surrounding chrome (`egui::Visuals` base) is dark.
    pub fn is_dark_chrome(self) -> bool {
        matches!(self, ThemeSet::Dark | ThemeSet::Charcoal)
    }

    fn from_u8(v: u8) -> ThemeSet {
        match v {
            1 => ThemeSet::Light,
            2 => ThemeSet::Charcoal,
            3 => ThemeSet::Classic,
            _ => ThemeSet::Dark,
        }
    }
}

/// Which palette set is showing. The app sets it every frame.
#[cfg(not(test))]
static ACTIVE_SET: AtomicU8 = AtomicU8::new(ThemeSet::Dark as u8);
/// Whether the UI uses green accents instead of blue.
#[cfg(not(test))]
static GREEN_ACCENT: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static ACTIVE_SET: std::cell::Cell<u8> = const { std::cell::Cell::new(ThemeSet::Dark as u8) };
    static GREEN_ACCENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Show the chosen palette set (`Dark`, `Light`, `Charcoal`, or `Classic`).
pub fn set_theme(set: ThemeSet) {
    #[cfg(not(test))]
    ACTIVE_SET.store(set as u8, Ordering::Relaxed);
    #[cfg(test)]
    ACTIVE_SET.with(|s| s.set(set as u8));
}

/// Switch the UI accent between green (`true`) and blue (`false`).
pub fn set_green_accent(green: bool) {
    #[cfg(not(test))]
    GREEN_ACCENT.store(green, Ordering::Relaxed);
    #[cfg(test)]
    GREEN_ACCENT.with(|g| g.set(green));
}

/// Whether the green UI accent is active.
pub fn green_accent() -> bool {
    #[cfg(not(test))]
    return GREEN_ACCENT.load(Ordering::Relaxed);
    #[cfg(test)]
    GREEN_ACCENT.with(std::cell::Cell::get)
}

/// Show the dark set (`true`) or the light set (`false`).
#[cfg(test)]
pub fn set_dark(dark: bool) {
    set_theme(if dark { ThemeSet::Dark } else { ThemeSet::Light });
}

/// The palette set currently active.
pub fn active_set() -> ThemeSet {
    #[cfg(not(test))]
    let v = ACTIVE_SET.load(Ordering::Relaxed);
    #[cfg(test)]
    let v = ACTIVE_SET.with(std::cell::Cell::get);
    ThemeSet::from_u8(v)
}

/// The set that is showing now. Panels call this when they paint.
pub fn pal() -> &'static Palette {
    match active_set() {
        ThemeSet::Dark => &DARK,
        ThemeSet::Light => &LIGHT,
        ThemeSet::Charcoal if green_accent() => &CHARCOAL_GREEN,
        ThemeSet::Charcoal => &CHARCOAL,
        ThemeSet::Classic => &CLASSIC,
    }
}

/// Base egui visuals for `set`, before user brightness and contrast adjustments.
#[cfg(test)]
pub fn visuals_for(set: ThemeSet) -> egui::Visuals {
    visuals_for_accent(set, green_accent())
}

/// Base egui visuals for `set` with optional green UI accent (`green = true`).
pub fn visuals_for_accent(set: ThemeSet, green: bool) -> egui::Visuals {
    match set {
        ThemeSet::Dark => {
            let mut v = egui::Visuals::dark();
            if green {
                v.widgets.active.bg_fill = Color32::from_rgb(34, 142, 88);
                v.selection.bg_fill = Color32::from_rgb(28, 124, 76);
                v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(236, 255, 244));
            }
            v
        }
        ThemeSet::Light => egui::Visuals::light(),
        ThemeSet::Charcoal => {
            let mut v = egui::Visuals::dark();
            v.panel_fill = Color32::from_rgb(35, 35, 35);
            v.window_fill = Color32::from_rgb(30, 30, 30);
            v.extreme_bg_color = Color32::from_rgb(22, 22, 22);
            v.faint_bg_color = Color32::from_rgb(40, 40, 40);
            v.code_bg_color = Color32::from_rgb(24, 24, 24);
            v.window_corner_radius = CornerRadius::same(2);
            v.window_stroke = Stroke::new(1.0, Color32::from_rgb(54, 54, 54));
            v.widgets.noninteractive.bg_fill = Color32::from_rgb(35, 35, 35);
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(52, 52, 52));
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(206, 206, 206));
            v.widgets.inactive.bg_fill = Color32::from_rgb(42, 42, 42);
            v.widgets.inactive.weak_bg_fill = Color32::from_rgb(35, 35, 35);
            v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(56, 56, 56));
            v.widgets.inactive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(206, 206, 206));
            v.widgets.inactive.corner_radius = CornerRadius::same(2);
            v.widgets.hovered.bg_fill = Color32::from_rgb(54, 54, 54);
            v.widgets.hovered.weak_bg_fill = Color32::from_rgb(46, 46, 46);
            v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(82, 82, 82));
            v.widgets.hovered.corner_radius = CornerRadius::same(2);
            v.widgets.open.bg_fill = Color32::from_rgb(46, 46, 46);
            v.widgets.open.bg_stroke = Stroke::new(1.0, Color32::from_rgb(76, 76, 76));
            v.widgets.open.corner_radius = CornerRadius::same(2);
            if green {
                v.widgets.active.bg_fill = Color32::from_rgb(36, 98, 68);
                v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(66, 214, 140));
                v.widgets.active.corner_radius = CornerRadius::same(2);
                v.selection.bg_fill = Color32::from_rgb(34, 86, 62);
                v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(132, 240, 184));
            } else {
                v.widgets.active.bg_fill = Color32::from_rgb(34, 78, 126);
                v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(56, 156, 240));
                v.widgets.active.corner_radius = CornerRadius::same(2);
                v.selection.bg_fill = Color32::from_rgb(34, 72, 114);
                v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(138, 204, 255));
            }
            v
        }
        ThemeSet::Classic => {
            let mut v = egui::Visuals::light();
            let chrome = Color32::from_rgb(212, 208, 200);
            let face = Color32::from_rgb(200, 196, 188);
            let hover = Color32::from_rgb(220, 216, 208);
            let pressed = Color32::from_rgb(180, 176, 168);
            let border = Color32::from_rgb(128, 128, 128);
            let highlight = if green { Color32::from_rgb(0, 104, 52) } else { Color32::from_rgb(10, 36, 106) };
            v.panel_fill = chrome;
            v.window_fill = chrome;
            v.extreme_bg_color = Color32::from_rgb(255, 255, 255);
            v.faint_bg_color = face;
            v.code_bg_color = Color32::from_rgb(232, 228, 220);
            v.window_corner_radius = CornerRadius::ZERO;
            v.window_stroke = Stroke::new(1.0, border);
            let ink = Color32::from_rgb(16, 16, 16);
            for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = CornerRadius::ZERO;
                w.fg_stroke = Stroke::new(1.0, ink);
            }
            v.widgets.noninteractive.bg_fill = chrome;
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
            v.widgets.inactive.bg_fill = face;
            v.widgets.inactive.weak_bg_fill = chrome;
            v.widgets.inactive.bg_stroke = Stroke::new(1.0, border);
            v.widgets.hovered.bg_fill = hover;
            v.widgets.hovered.weak_bg_fill = hover;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(64, 64, 64));
            v.widgets.active.bg_fill = pressed;
            v.widgets.active.weak_bg_fill = pressed;
            v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(32, 32, 32));
            v.widgets.open.bg_fill = face;
            v.widgets.open.weak_bg_fill = face;
            v.widgets.open.bg_stroke = Stroke::new(1.0, border);
            v.selection.bg_fill = highlight;
            v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            v
        }
    }
}
