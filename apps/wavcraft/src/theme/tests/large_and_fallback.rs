//! Large-controls accessibility sizing and system fallback font tests.

use super::*;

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
