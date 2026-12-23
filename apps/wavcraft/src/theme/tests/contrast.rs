//! WCAG contrast of the roles the dialogs and the editor draw with, computed for every set.

use super::*;

const SETS: [(ThemeSet, bool); 8] = [
    (ThemeSet::Dark, false),
    (ThemeSet::Dark, true),
    (ThemeSet::Light, false),
    (ThemeSet::Light, true),
    (ThemeSet::Charcoal, false),
    (ThemeSet::Charcoal, true),
    (ThemeSet::Classic, false),
    (ThemeSet::Classic, true),
];

/// Run `check` for every set and accent with that set showing.
fn every_set(check: impl Fn(&str, &egui::Visuals, &Palette)) {
    for (set, green) in SETS {
        set_green_accent(green);
        set_theme(set);
        check(&format!("{set:?} green={green}"), &visuals_for_accent(set, green), pal());
    }
    set_green_accent(false);
    set_theme(ThemeSet::Dark);
}

#[track_caller]
fn at_least(min: f32, fg: Color32, bg: Color32, what: &str) {
    let ratio = contrast_ratio(fg, bg);
    assert!(ratio >= min, "{what}: {ratio:.2}:1 is under {min}:1 ({fg:?} on {bg:?})");
}

#[test]
fn the_ratio_is_wcag_s() {
    assert!((contrast_ratio(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
    assert!((contrast_ratio(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 1e-6);
    assert!((contrast_ratio(Color32::from_gray(119), Color32::WHITE) - 4.48).abs() < 0.01);
}

#[test]
fn weak_text_control_text_and_links_read_on_every_chrome() {
    every_set(|name, v, _| {
        for (ground, g) in [("window", v.window_fill), ("panel", v.panel_fill)] {
            at_least(4.5, v.weak_text_color(), g, &format!("{name} weak text on {ground}"));
            at_least(4.5, v.widgets.noninteractive.fg_stroke.color, g, &format!("{name} label on {ground}"));
            at_least(4.5, v.widgets.inactive.fg_stroke.color, g, &format!("{name} control text on {ground}"));
            at_least(4.5, v.hyperlink_color, g, &format!("{name} link on {ground}"));
        }
    });
}

#[test]
fn control_edges_stand_three_to_one_off_the_dialog() {
    every_set(|name, v, p| {
        assert_eq!(v.widgets.inactive.bg_stroke.color, p.control_edge, "{name}");
        assert!(v.widgets.inactive.bg_stroke.width >= 1.0, "{name}");
        at_least(3.0, v.widgets.inactive.bg_stroke.color, v.window_fill, &format!("{name} edge on window"));
        at_least(3.0, v.widgets.inactive.bg_stroke.color, v.panel_fill, &format!("{name} edge on panel"));
    });
}

#[test]
fn chosen_controls_use_the_palette_and_read() {
    every_set(|name, v, p| {
        at_least(4.5, v.selection.stroke.color, v.selection.bg_fill, &format!("{name} selected text"));
        if !(name.contains("green=true") && (name.starts_with("Dark") || name.starts_with("Classic"))) {
            assert_eq!((v.selection.bg_fill, v.selection.stroke.color), (p.selected_fill, p.selected_text), "{name}");
        }
    });
}

#[test]
fn plots_on_the_background_role_read() {
    every_set(|name, _, p| {
        at_least(3.0, p.ok, p.background, &format!("{name} response curve"));
        at_least(3.0, p.text_strong, p.background, &format!("{name} band edges"));
        at_least(4.5, p.canvas_text, p.background, &format!("{name} canvas labels"));
    });
}

#[test]
fn channel_waveforms_stand_off_the_ground_and_dark_sets_keep_theirs() {
    every_set(|name, _, p| {
        for ch in 0..8 {
            let core = wavcraft_core::channel_color(ch);
            let [r, g, b] = wave_on(p.background, core);
            at_least(3.0, Color32::from_rgb(r, g, b), p.background, &format!("{name} channel {ch}"));
            if !name.starts_with("Light") {
                assert_eq!([r, g, b], core, "{name} channel {ch} is the core's own colour");
            }
        }
    });
}
