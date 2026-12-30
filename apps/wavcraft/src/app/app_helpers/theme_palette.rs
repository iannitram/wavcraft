//! Theme colour defaults, active theme set lookup, and spectrogram palettes.

use crate::app::*;

/// The keys of the colour items, in the order of [`appearance::ITEMS`].
pub(in crate::app) const COLOR_KEYS: [&str; 5] = ["color.waveform", "color.selection", "color.cursor", "color.playhead", "color.background"];

/// The colour an item has when nothing overrides it, as red, green, blue.
pub(in crate::app) fn default_rgb(item: &str, settings: &Settings) -> [u8; 3] {
    let c = match item {
        "waveform" => return settings.waveform_rgb(),
        "selection" => theme::pal().selection,
        "cursor" => theme::pal().cursor,
        "playhead" => theme::pal().playhead,
        _ => theme::pal().background,
    };
    [c.r(), c.g(), c.b()]
}

/// Pick the palette set from the theme preference ("system" asks `ctx`) and make `theme::pal()`
/// return it, so every panel paints with it. `apply_look` calls this every frame.
pub(in crate::app) fn show_theme_set(preference: settings::Theme, ctx: &egui::Context) -> theme::ThemeSet {
    let set = match preference {
        settings::Theme::Dark => theme::ThemeSet::Dark,
        settings::Theme::Light => theme::ThemeSet::Light,
        settings::Theme::Charcoal => theme::ThemeSet::Charcoal,
        settings::Theme::Classic => theme::ThemeSet::Classic,
        settings::Theme::System => {
            if ctx.system_theme().is_none_or(|t| t == egui::Theme::Dark) {
                theme::ThemeSet::Dark
            } else {
                theme::ThemeSet::Light
            }
        }
    };
    theme::set_theme(set);
    set
}

/// `v` in thousandths, for comparing settings that are floats.
pub(in crate::app) fn milli(v: f32) -> i32 {
    (v * 1000.0).round() as i32
}

/// `c` with its distance from mid grey multiplied by `k` (1: unchanged), kept in range.
pub(in crate::app) fn contrast(c: Color32, k: f32) -> Color32 {
    let m = |v: u8| ((f32::from(v) - 128.0) * k + 128.0).round().clamp(0.0, 255.0) as u8;
    theme::rgba(m(c.r()), m(c.g()), m(c.b()), c.a())
}

/// 256 colours along `which`'s ramp (quiet to loud), with brightness and contrast applied.
pub(in crate::app) fn palette(which: settings::SpecPalette, brightness: f32, contrast_k: f32) -> Vec<Color32> {
    let stops = which.stops();
    (0..256)
        .map(|i| {
            let t = i as f32 / 255.0;
            let hi = stops.iter().position(|s| s.0 >= t).unwrap_or(stops.len() - 1).max(1);
            let (a, b) = (stops[hi - 1], stops[hi]);
            let f = ((t - a.0) / (b.0 - a.0).max(1e-6)).clamp(0.0, 1.0);
            let mix = |k: usize| (a.1[k] + (b.1[k] - a.1[k]) * f).round() as u8;
            contrast(brighten(theme::rgb(mix(0), mix(1), mix(2)), brightness), contrast_k)
        })
        .collect()
}
