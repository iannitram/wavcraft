//! Scanner checks ensuring UI sources contain no inline `Color32` literals.

use super::*;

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
