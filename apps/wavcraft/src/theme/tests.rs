use egui::{Color32, CornerRadius};
use std::path::PathBuf;

use super::fonts::{read_font_file, system_fallback_groups};
use super::*;

/// The roles that must change between the dark and the light set. `white`, `black` and the
/// fixed `CHANNEL` colours are not in this list: they are the same in both on purpose.
fn themed(p: &Palette) -> Vec<(&'static str, Color32)> {
    vec![
        ("background", p.background),
        ("well", p.well),
        ("ruler", p.ruler),
        ("button_off", p.button_off),
        ("meter_track", p.meter_track),
        ("track_header", p.track_header),
        ("track_header_selected", p.track_header_selected),
        ("track_header_idle", p.track_header_idle),
        ("track_lane", p.track_lane),
        ("grid", p.grid),
        ("hairline", p.hairline),
        ("divider", p.divider),
        ("text", p.text),
        ("text_strong", p.text_strong),
        ("text_dim", p.text_dim),
        ("text_faint", p.text_faint),
        ("canvas_text", p.canvas_text),
        ("alert", p.alert),
        ("cursor", p.cursor),
        ("caution", p.caution),
        ("ok", p.ok),
        ("ok_dim", p.ok_dim),
        ("accent", p.accent),
        ("accent_fill", p.accent_fill),
        ("range_fill", p.range_fill),
        ("selection", p.selection),
        ("playhead", p.playhead),
        ("timecode", p.timecode),
        ("band_fill", p.band_fill),
        ("band_outline", p.band_outline),
        ("marker", p.marker),
        ("map_silence", p.map_silence),
        ("map_speech", p.map_speech),
        ("map_loud", p.map_loud),
    ]
}

#[test]
fn every_themed_role_differs_between_dark_and_light() {
    for ((name, dark), (_, light)) in themed(&DARK).into_iter().zip(themed(&LIGHT)) {
        assert_ne!(dark, light, "role {name} is the same in both sets");
    }
}

#[test]
fn metrics_have_the_default_values() {
    let m = metrics_for(false);
    assert_eq!(m.nav_height, 34.0);
    assert_eq!(m.ruler_height, 22.0);
    assert_eq!(m.handle_grab, 6.0);
    assert_eq!(m.space_m, 8.0);
    assert_eq!(m.space_3, 3.0);
    assert_eq!(m.space_6, 6.0);
    assert_eq!(m.space_10, 10.0);
    assert_eq!(m.line_width, 1.0);
    assert_eq!((m.text_9, m.text_10, m.text_12, m.text_14, m.text_large), (9.0, 10.0, 12.0, 14.0, 34.0));
    assert_eq!(m.preferences_dialog_width, 760.0);
    assert_eq!((m.float_min_width, m.float_min_height), (160.0, 100.0));
    assert_eq!((m.about_dialog_width, m.about_dialog_height), (640.0, 480.0));
    assert_eq!((m.shortcuts_dialog_width, m.shortcuts_dialog_height), (420.0, 560.0));
    assert_eq!((m.shortcut_editor_width, m.shortcut_key_unit), (460.0, 27.0));
    assert_eq!((m.batch_dialog_width, m.diagnostics_dialog_width, m.diagnostics_anchor_offset_y, m.stats_dialog_width), (520.0, 420.0, 40.0, 420.0));
    assert_eq!((m.amplitude_hud_width, m.amplitude_hud_height, m.amplitude_hud_inset), (260.0, 90.0, 8.0));
    assert_eq!((m.text_field_tiny_width, m.text_field_compact_width, m.text_field_short_width, m.text_field_small_width), (36.0, 40.0, 48.0, 70.0));
    assert_eq!((m.text_field_narrow_width, m.text_field_mid_width, m.text_field_name_width, m.text_field_standard_width), (80.0, 90.0, 110.0, 120.0));
    assert_eq!(
        (m.text_field_medium_width, m.text_field_preset_width, m.text_field_wide_width, m.text_field_pattern_width),
        (140.0, 150.0, 160.0, 180.0)
    );
    assert_eq!(m.progress_width, 120.0);
    assert_eq!(m.time_input_width, 260.0);
    assert_eq!((m.channel_chip_width, m.channel_chip_height), (34.0, 14.0));
    assert_eq!((m.channel_button_width, m.channel_button_height), (26.0, 16.0));
    assert_eq!(m.video_panel_width, 360.0);
    assert_eq!(m.metadata_panel_width, 260.0);
    assert_eq!(m.mixer_panel_height, 260.0);
    assert_eq!((m.divider_corner_hit_size, m.spectral_divider_height), (20.0, 8.0));
    assert_eq!((m.panel_menu_button_width, m.panel_menu_button_height), (26.0, 20.0));
    assert_eq!((m.meter_panel_height, m.mixer_meter_width, m.mixer_meter_height, m.finding_row_height), (54.0, 12.0, 120.0, 28.0));
    assert_eq!(
        (m.multitrack_header_width, m.multitrack_row_height, m.multitrack_ruler_height, m.multitrack_clip_tag_height),
        (246.0, 96.0, 22.0, 14.0)
    );
    let all = [
        m.nav_height,
        m.ruler_height,
        m.freq_ruler_width,
        m.amp_ruler_width,
        m.handle_grab,
        m.control_height,
        m.text_small,
        m.space_xs,
        m.space_3,
        m.space_s,
        m.space_m,
        m.space_l,
        m.space_6,
        m.space_10,
        m.line_width,
        m.text_9,
        m.text_10,
        m.text_12,
        m.text_14,
        m.text_large,
        m.preferences_dialog_width,
        m.preferences_list_width,
        m.preferences_page_height,
        m.preferences_ok_width,
        m.preferences_field_width,
        m.float_min_width,
        m.float_min_height,
        m.about_dialog_width,
        m.about_dialog_height,
        m.shortcuts_dialog_width,
        m.shortcuts_dialog_height,
        m.shortcut_editor_width,
        m.shortcut_key_unit,
        m.batch_dialog_width,
        m.diagnostics_dialog_width,
        m.diagnostics_anchor_offset_y,
        m.stats_dialog_width,
        m.amplitude_hud_width,
        m.amplitude_hud_height,
        m.amplitude_hud_inset,
        m.text_field_tiny_width,
        m.text_field_compact_width,
        m.text_field_short_width,
        m.text_field_small_width,
        m.text_field_narrow_width,
        m.text_field_mid_width,
        m.text_field_name_width,
        m.text_field_standard_width,
        m.text_field_medium_width,
        m.text_field_preset_width,
        m.text_field_wide_width,
        m.text_field_pattern_width,
        m.progress_width,
        m.time_input_width,
        m.channel_chip_width,
        m.channel_chip_height,
        m.channel_button_width,
        m.channel_button_height,
        m.video_panel_width,
        m.metadata_panel_width,
        m.mixer_panel_height,
        m.divider_corner_hit_size,
        m.spectral_divider_height,
        m.panel_menu_button_width,
        m.panel_menu_button_height,
        m.meter_panel_height,
        m.mixer_meter_width,
        m.mixer_meter_height,
        m.finding_row_height,
        m.multitrack_header_width,
        m.multitrack_row_height,
        m.multitrack_ruler_height,
        m.multitrack_clip_tag_height,
        m.text_8_5,
        m.text_9_5,
        m.text_10_5,
        m.space_5,
        m.space_14,
        m.space_16,
        m.mixer_fader_width,
        m.mixer_fader_cap_width,
        m.mixer_fader_cap_height,
        m.mixer_meter_strip_width,
        m.mixer_colour_bar_height,
        m.mt_rack_power_size,
        m.mt_rack_curve_width,
        m.mt_rack_curve_height,
        m.multitrack_playhead_cap,
        m.multitrack_track_name_width,
        m.eq_preset_name_width,
        m.eq_gain_gap,
        m.eq_button_width,
        m.eq_button_height,
        m.eq_gain_slider_inset,
        m.eq_band_switch_width,
        m.eq_band_switch_height,
        m.rack_preset_name_width,
        m.marker_name_width,
    ];
    assert!(all.iter().all(|v| *v > 0.0), "every size is above 0: {all:?}");
    let _guard = SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_large(false);
    assert_eq!(metrics(), m, "metrics() gives the defaults with Large controls off");
}

#[test]
fn large_controls_are_at_least_44_px() {
    let large = metrics_for(true);
    assert_eq!(large.control_height, 44.0);
    assert_eq!(large.handle_grab, 22.0, "22 px each side: a 44 px target");
    let normal = metrics_for(false);
    assert_eq!(normal, DEFAULT_METRICS);
    assert_eq!((normal.control_height, normal.handle_grab), (18.0, 6.0));
    let _guard = SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_large(true);
    assert_eq!(metrics(), large);
    set_large(false);
    assert_eq!(metrics(), normal);
}

#[test]
fn switching_the_set_changes_what_panels_read() {
    let _guard = SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_dark(true);
    assert_eq!(pal(), &DARK);
    assert_ne!(pal().background, LIGHT.background);
    set_dark(false);
    assert_eq!(pal(), &LIGHT);
    assert_ne!(pal().text, DARK.text);
    set_theme(ThemeSet::Charcoal);
    assert_eq!(pal(), &CHARCOAL);
    assert!(active_set().is_dark_chrome());
    assert_ne!(CHARCOAL.background, DARK.background);
    set_theme(ThemeSet::Classic);
    assert_eq!(pal(), &CLASSIC);
    assert!(!active_set().is_dark_chrome());
    assert_eq!(CLASSIC.background, Color32::BLACK);
    assert_ne!(CLASSIC.ruler, DARK.ruler);
    assert_ne!(CLASSIC.canvas_text, CLASSIC.background);
    let classic_v = visuals_for(ThemeSet::Classic);
    assert_eq!(classic_v.window_corner_radius, CornerRadius::ZERO);
    let charcoal_v = visuals_for(ThemeSet::Charcoal);
    assert_ne!(charcoal_v.panel_fill, egui::Visuals::dark().panel_fill);
    set_green_accent(true);
    set_theme(ThemeSet::Charcoal);
    assert_eq!(pal(), &CHARCOAL_GREEN);
    let green_v = visuals_for(ThemeSet::Charcoal);
    assert!(green_v.selection.bg_fill.g() > green_v.selection.bg_fill.b(), "green accent uses green selection fill");
    set_green_accent(false);
    set_dark(true);
}

/// Sources of the UI, read from disk. Test modules, `*_tests.rs` files and `src/theme/` are not UI code.
fn ui_sources() -> Vec<(String, String)> {
    let src_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let theme_dir = src_dir.join("theme");
    let mut pending = vec![src_dir];
    let mut out = Vec::new();
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if path != theme_dir {
                    pending.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs") && name != "theme.rs" && !name.ends_with("_tests.rs") {
                out.push((name, std::fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
    out
}

/// Each line of `src` (outside test modules and comments) that names a colour value:
/// a `Color32` constructor such as `from_rgb`, or a named colour such as `WHITE`.
fn inline_colours(src: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut skipping_test_mod: Option<i32> = None;
    let mut pending_cfg_test = false;
    for (i, line) in src.lines().enumerate() {
        let t = line.trim_start();
        if let Some(depth) = skipping_test_mod.as_mut() {
            *depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
            if *depth <= 0 {
                skipping_test_mod = None;
            }
            continue;
        }
        if t.starts_with("#[cfg(test)]") {
            pending_cfg_test = true;
            continue;
        }
        if pending_cfg_test && (t.starts_with("mod ") || t.starts_with("pub mod ")) && line.contains('{') {
            let depth = line.matches('{').count() as i32 - line.matches('}').count() as i32;
            if depth > 0 {
                skipping_test_mod = Some(depth);
            }
            pending_cfg_test = false;
            continue;
        }
        pending_cfg_test = false;
        if t.starts_with("//") {
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find("Color32::") {
            let after = &rest[at + "Color32::".len()..];
            let named = after.chars().next().is_some_and(|c| c.is_ascii_uppercase());
            if after.starts_with("from_") || named {
                found.push((i + 1, line.trim().to_string()));
                break;
            }
            rest = after;
        }
    }
    found
}

#[test]
fn scanner_flags_inline_colour_values() {
    assert_eq!(inline_colours("let c = egui::Color32::from_rgb(1, 2, 3);").len(), 1);
    assert_eq!(inline_colours("ui.colored_label(Color32::LIGHT_RED, t);").len(), 1);
    assert_eq!(inline_colours("p.rect_filled(r, 0.0, Color32::from_gray(24));").len(), 1);
    assert!(inline_colours("let c = theme::pal().alert;").is_empty());
    assert!(inline_colours("let c = theme::rgb(1, 2, 3);").is_empty());
    assert!(inline_colours("// Color32::from_rgb(1, 2, 3) in a comment").is_empty());
    assert!(inline_colours("fn f(c: Color32) -> Color32 { c }").is_empty());
    assert!(inline_colours("#[cfg(test)]\nmod tests {\n    fn t() { Color32::from_rgb(1, 2, 3); }\n}\n").is_empty());
}

/// The argument text of a call whose `(` is at byte `open` in `line`: from after the `(` up to
/// its matching `)`, or the rest of the line if the `)` is missing.
fn call_args(line: &str, open: usize) -> &str {
    let rest = &line[open + 1..];
    let mut depth = 0i32;
    for (k, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return &rest[..k],
            ')' => depth -= 1,
            _ => {}
        }
    }
    rest
}

/// True if `args` holds a non-zero float literal: digits, `.`, digits, with an optional `f32`
/// suffix (which does not change the result). The first digit must not follow a letter,
/// digit or `_`, so `x1.5` is not a literal. `0.0` and `0.00` are zero.
fn has_nonzero_float(args: &str) -> bool {
    let b = args.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let starts_token = b[i].is_ascii_digit() && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'));
        if !starts_token {
            i += 1;
            continue;
        }
        let int_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let int_end = i;
        if i < b.len() && b[i] == b'.' {
            let frac_start = i + 1;
            let mut j = frac_start;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            if j > frac_start && b[int_start..int_end].iter().chain(&b[frac_start..j]).any(|&d| d != b'0') {
                return true;
            }
            i = j;
        }
    }
    false
}

/// Each line of `src` (outside test modules and comments) that puts a non-zero float literal
/// in a size or spacing call: `add_space`, `vec2`, `min_size`, `default_size`, `default_width`,
/// `desired_width`, `FontId::` or `.size(`. `moved_files_have_no_inline_sizes` runs it on UI
/// files moved onto metrics (starting with `app.rs` in M3.4).
fn inline_sizes(src: &str) -> Vec<(usize, String)> {
    const SIZE_CALLS: [&str; 8] = ["add_space(", "vec2(", "min_size(", "default_size(", "default_width(", "desired_width(", "FontId::", ".size("];
    let mut found = Vec::new();
    let mut skipping_test_mod: Option<i32> = None;
    let mut pending_cfg_test = false;
    for (i, line) in src.lines().enumerate() {
        let t = line.trim_start();
        if let Some(depth) = skipping_test_mod.as_mut() {
            *depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
            if *depth <= 0 {
                skipping_test_mod = None;
            }
            continue;
        }
        if t.starts_with("#[cfg(test)]") {
            pending_cfg_test = true;
            continue;
        }
        if pending_cfg_test && (t.starts_with("mod ") || t.starts_with("pub mod ")) && line.contains('{') {
            let depth = line.matches('{').count() as i32 - line.matches('}').count() as i32;
            if depth > 0 {
                skipping_test_mod = Some(depth);
            }
            pending_cfg_test = false;
            continue;
        }
        pending_cfg_test = false;
        if t.starts_with("//") {
            continue;
        }
        let flagged = SIZE_CALLS.iter().any(|pat| {
            let mut from = 0;
            while let Some(at) = line.get(from..).and_then(|rest| rest.find(pat)) {
                let start = from + at;
                let open = line.get(start..).and_then(|rest| rest.find('(')).map(|o| start + o);
                if open.is_some_and(|o| has_nonzero_float(call_args(line, o))) {
                    return true;
                }
                from = start + pat.len();
            }
            false
        });
        if flagged {
            found.push((i + 1, line.trim().to_string()));
        }
    }
    found
}

#[test]
fn scanner_flags_inline_sizes() {
    assert_eq!(inline_sizes("ui.add_space(6.0);").len(), 1);
    assert_eq!(inline_sizes("let s = egui::vec2(640.0, 480.0);").len(), 1);
    assert!(inline_sizes("ui.add_space(theme::metrics().space_s);").is_empty());
    assert!(inline_sizes("let s = vec2(0.0, 0.0);").is_empty());
    assert_eq!(inline_sizes("let f = FontId::proportional(13.0);").len(), 1);
    assert_eq!(inline_sizes("ui.set_min_size(vec2(0.0, 18.0));").len(), 1);
    assert!(inline_sizes("// ui.add_space(6.0) in a comment").is_empty());
    assert!(inline_sizes("#[cfg(test)]\nmod tests {\n    fn t() { ui.add_space(6.0); }\n}\n").is_empty());
    assert_eq!(inline_sizes("a\nui.add_space(6.0);\n"), vec![(2, "ui.add_space(6.0);".to_string())]);
    assert!(inline_sizes("let x = ui.add_space(x1.5);").is_empty());
    assert_eq!(inline_sizes("ui.add_space(6.0f32);").len(), 1);
}

#[test]
fn no_inline_sizes_in_ui_sources() {
    let sources = ui_sources();
    assert!(!sources.is_empty(), "the UI sources were not found");
    let mut bad = Vec::new();
    for (file, src) in &sources {
        for (line, text) in inline_sizes(src) {
            bad.push(format!("{file}:{line}: {text}"));
        }
    }
    assert!(bad.is_empty(), "inline size values in the UI (use theme::metrics()):\n{}", bad.join("\n"));
}

#[test]
fn fallback_fonts_degrade_cleanly_and_cover_non_ascii_when_supplied() {
    let default_defs = egui::FontDefinitions::default();
    let (defs_missing, count_missing) = build_font_definitions_with_fallbacks(&[PathBuf::from("/nonexistent/wavcraft_missing_font.ttf")]);
    assert_eq!(count_missing, 0, "missing paths load nothing");
    assert_eq!(defs_missing.font_data.len(), default_defs.font_data.len(), "bundled fonts remain intact");

    let ctx = egui::Context::default();
    assert_eq!(install_system_fallback_fonts_from(&ctx, &[PathBuf::from("/nonexistent/wavcraft_missing_font.ttf")]), 0);

    let loaded = install_system_fallback_fonts(&ctx);
    let font = egui::FontId::proportional(14.0);
    let mut sample_width = 0.0f32;
    let mut cjk_glyph_present = false;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let sample = "Caf\u{00e9} \u{65e5}\u{672c}\u{8a9e}";
        let galley = ui.fonts_mut(|f| f.layout_no_wrap(sample.to_string(), font.clone(), Color32::WHITE));
        sample_width = galley.size().x;
        cjk_glyph_present = ui.fonts_mut(|f| f.has_glyphs(&font, sample));
    });
    output.textures_delta.clear();
    assert!(sample_width > 0.0, "text renders without panic whether or not system fonts are present");
    let has_cjk_on_host = system_fallback_groups().into_iter().nth(1).is_some_and(|group| group.into_iter().any(|p| read_font_file(&p).is_some()));
    if has_cjk_on_host {
        assert!(loaded > 0, "at least one fallback font loads when system fonts exist");
        assert!(cjk_glyph_present, "CJK glyph coverage is available when a CJK fallback font is supplied");
    }
}

#[test]
fn no_inline_colour_values_in_ui_sources() {
    let sources = ui_sources();
    assert!(!sources.is_empty(), "the UI sources were not found");
    let mut bad = Vec::new();
    for (file, src) in &sources {
        for (line, text) in inline_colours(src) {
            bad.push(format!("{file}:{line}: {text}"));
        }
    }
    assert!(bad.is_empty(), "inline colour values in the UI (use theme::pal() or theme::rgb):\n{}", bad.join("\n"));
}
