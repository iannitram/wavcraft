use egui::{Color32, CornerRadius, Stroke};

#[cfg(test)]
use super::state::green_accent;
use super::state::{ThemeSet, palette_for};

/// Base egui visuals for `set`, before user brightness and contrast adjustments.
#[cfg(test)]
pub fn visuals_for(set: ThemeSet) -> egui::Visuals {
    visuals_for_accent(set, green_accent())
}

/// Base egui visuals for `set` with optional green UI accent (`green = true`).
pub fn visuals_for_accent(set: ThemeSet, green: bool) -> egui::Visuals {
    let mut v = match set {
        ThemeSet::Dark => dark_visuals(green),
        ThemeSet::Light => egui::Visuals::light(),
        ThemeSet::Charcoal => charcoal_visuals(green),
        ThemeSet::Classic => classic_visuals(green),
    };
    apply_roles(&mut v, set, green);
    v
}

/// The colours every set takes from its palette, over egui's own.
fn apply_roles(v: &mut egui::Visuals, set: ThemeSet, green: bool) {
    let pal = palette_for(set, green);
    v.weak_text_color = Some(pal.text_dim);
    v.hyperlink_color = pal.accent;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.control_edge);
    if matches!(set, ThemeSet::Dark | ThemeSet::Light) {
        v.widgets.noninteractive.fg_stroke.color = pal.text;
        v.widgets.inactive.fg_stroke.color = pal.text;
    }
    // The green accent keeps its own selection colours in Dark and Classic (set above).
    if !(green && matches!(set, ThemeSet::Dark | ThemeSet::Classic)) {
        v.selection.bg_fill = pal.selected_fill;
        v.selection.stroke = Stroke::new(1.0, pal.selected_text);
    }
}

fn dark_visuals(green: bool) -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    if green {
        v.widgets.active.bg_fill = Color32::from_rgb(34, 142, 88);
        v.selection.bg_fill = Color32::from_rgb(28, 124, 76);
        v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(236, 255, 244));
    }
    v
}

fn charcoal_visuals(green: bool) -> egui::Visuals {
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
    } else {
        v.widgets.active.bg_fill = Color32::from_rgb(34, 78, 126);
        v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(56, 156, 240));
        v.widgets.active.corner_radius = CornerRadius::same(2);
    }
    v
}

fn classic_visuals(green: bool) -> egui::Visuals {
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
