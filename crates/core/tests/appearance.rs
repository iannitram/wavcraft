//! f94: the Appearance page's colour settings: colour parsing, the colour keys, named presets
//! (save, load, delete, round trip through the settings file).

use wavcraft_core::appearance::{format_hex, parse_hex};
use wavcraft_core::settings::{KEYS, Settings};

#[test]
fn colour_parsing() {
    assert_eq!(parse_hex("#ff8000"), Some([255, 128, 0]));
    assert_eq!(parse_hex("#FF8000"), Some([255, 128, 0]));
    assert_eq!(parse_hex("  #0a0b0c "), Some([10, 11, 12]));
    assert_eq!(parse_hex("ff8000"), None, "the # is required");
    assert_eq!(parse_hex("#fff"), None);
    assert_eq!(parse_hex("#ff80000"), None);
    assert_eq!(parse_hex("#gg0000"), None);
    assert_eq!(parse_hex("#+f0000"), None);
    assert_eq!(parse_hex(""), None);
    assert_eq!(format_hex([255, 128, 0]), "#ff8000");
    assert_eq!(parse_hex(&format_hex([1, 2, 3])), Some([1, 2, 3]));
}

#[test]
fn colour_keys_default_set_and_refuse() {
    let mut s = Settings::default();
    for item in ["waveform", "selection", "cursor", "playhead", "background"] {
        let key = format!("color.{item}");
        assert!(KEYS.contains(&key.as_str()), "{key} is listed in KEYS");
        assert_eq!(s.get(&key).unwrap(), "default");
        s.set(&key, "#102030").unwrap();
        assert_eq!(s.get(&key).unwrap(), "#102030");
        assert!(s.set(&key, "red").is_err());
        assert!(s.set(&key, "#12").is_err());
        assert_eq!(s.get(&key).unwrap(), "#102030", "a bad value changes nothing");
        s.set(&key, "default").unwrap();
        assert_eq!(s.get(&key).unwrap(), "default");
    }
    assert_eq!(s.get("spec_palette").unwrap(), "ember");
    s.set("spec_palette", "glacier").unwrap();
    assert!(s.set("spec_palette", "rainbow").is_err());
    assert_eq!(s.get("ui_contrast").unwrap(), "1");
    s.set("ui_contrast", "1.25").unwrap();
    assert!(s.set("ui_contrast", "3").is_err());
    assert!(s.set("color.nothing", "#000000").is_err());
}

#[test]
fn presets_save_load_delete() {
    let mut s = Settings::default();
    s.set("color.waveform", "#112233").unwrap();
    s.set("color.cursor", "#445566").unwrap();
    s.set("spec_palette", "forest").unwrap();
    s.set("ui_brightness", "0.8").unwrap();
    s.set("ui_contrast", "1.2").unwrap();
    s.save_preset("Night Owl").unwrap();
    assert_eq!(s.preset_names(), vec!["Night Owl".to_string()]);

    s.set("color.waveform", "default").unwrap();
    s.set("spec_palette", "ember").unwrap();
    s.set("ui_brightness", "1").unwrap();
    s.set("ui_contrast", "1").unwrap();
    s.load_preset("Night Owl").unwrap();
    assert_eq!(s.get("color.waveform").unwrap(), "#112233");
    assert_eq!(s.get("color.cursor").unwrap(), "#445566");
    assert_eq!(s.get("color.selection").unwrap(), "default");
    assert_eq!(s.get("spec_palette").unwrap(), "forest");
    assert_eq!(s.get("ui_brightness").unwrap(), "0.8");
    assert_eq!(s.get("ui_contrast").unwrap(), "1.2");

    // Saving under the same name replaces it; names are matched exactly.
    s.set("color.waveform", "#abcdef").unwrap();
    s.save_preset("Night Owl").unwrap();
    assert_eq!(s.preset_names().len(), 1);
    assert!(s.load_preset("night owl").is_err());
    assert!(s.delete_preset("nothing").is_err());
    s.delete_preset("Night Owl").unwrap();
    assert!(s.preset_names().is_empty());
    assert!(s.load_preset("Night Owl").is_err());
}

#[test]
fn preset_names_are_checked() {
    let mut s = Settings::default();
    for bad in ["", "   ", "a;b", "a=b", "a\nb", &"x".repeat(33)] {
        assert!(s.save_preset(bad).is_err(), "{bad:?} refused");
    }
    assert!(s.save_preset("Soft - dusk_2").is_ok());
}

#[test]
fn presets_and_colours_round_trip_through_the_file() {
    let dir = std::env::temp_dir().join(format!("wavcraft-f94-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("settings.txt");
    let mut s = Settings::default();
    s.set("color.background", "#010203").unwrap();
    s.set("color.selection", "#0a0b0c").unwrap();
    s.set("spec_palette", "mono").unwrap();
    s.set("ui_contrast", "0.75").unwrap();
    s.save_preset("First").unwrap();
    s.set("color.playhead", "#ffffff").unwrap();
    s.save_preset("Second one").unwrap();
    s.save(&file).unwrap();

    let back = Settings::load(&file);
    for k in ["color.background", "color.selection", "color.playhead", "color.waveform", "spec_palette", "ui_contrast"] {
        assert_eq!(back.get(k).unwrap(), s.get(k).unwrap(), "{k}");
    }
    assert_eq!(back.preset_names(), vec!["First".to_string(), "Second one".to_string()]);
    let mut back = back;
    back.load_preset("First").unwrap();
    assert_eq!(back.get("color.playhead").unwrap(), "default");
    assert_eq!(back.get("color.background").unwrap(), "#010203");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_preset_line_is_ignored() {
    let s = Settings::parse(
        "appearance_preset = broken;nonsense\nappearance_preset = Ok;color.cursor=#000001;spec_palette=dusk\nappearance_preset = Bad;color.cursor=zzz\n",
    );
    assert_eq!(s.preset_names(), vec!["Ok".to_string()]);
}

#[test]
fn charcoal_and_classic_themes_round_trip_and_adjust_default_waveform() {
    use wavcraft_core::settings::{Theme, WaveColour};

    let mut s = Settings::default();
    let base_green = s.waveform_rgb();

    s.set("theme", "charcoal").unwrap();
    assert_eq!(s.theme, Theme::Charcoal);
    assert_eq!(s.get("theme").unwrap(), "charcoal");
    assert_ne!(s.waveform_rgb(), base_green);
    let parsed_charcoal = Settings::parse(&s.to_text());
    assert_eq!(parsed_charcoal.theme, Theme::Charcoal);

    s.set("theme", "classic").unwrap();
    assert_eq!(s.theme, Theme::Classic);
    assert_eq!(s.get("theme").unwrap(), "classic");
    assert_eq!(s.waveform_rgb(), [0, 240, 72], "classic theme uses phosphor green by default");
    let parsed_classic = Settings::parse(&s.to_text());
    assert_eq!(parsed_classic.theme, Theme::Classic);

    // An explicit non-green waveform pick always wins over the theme default.
    s.set("waveform_colour", "amber").unwrap();
    assert_eq!(s.waveform_rgb(), WaveColour::Amber.rgb());

    s.set("layout_style", "workbench").unwrap();
    assert_eq!(s.get("layout_style").unwrap(), "workbench");
    assert_eq!(Settings::parse(&s.to_text()).layout_style, wavcraft_core::settings::LayoutStyle::Workbench);
    assert!(s.set("layout_style", "unknown").is_err());

    s.set("ui_accent", "green").unwrap();
    assert_eq!(s.get("ui_accent").unwrap(), "green");
    assert_eq!(Settings::parse(&s.to_text()).ui_accent, wavcraft_core::settings::UiAccent::Green);
    assert!(s.set("ui_accent", "purple").is_err());

    s.set("startup_view", "multitrack").unwrap();
    assert_eq!(s.get("startup_view").unwrap(), "multitrack");
    assert_eq!(Settings::parse(&s.to_text()).startup_view, wavcraft_core::settings::StartupView::Multitrack);
    assert!(s.set("startup_view", "other").is_err());
}

#[test]
fn a_saved_studio_theme_and_layout_read_as_charcoal_and_workbench() {
    use wavcraft_core::settings::{LayoutStyle, Theme};

    // Before 2026-12-09 the Charcoal theme and the Workbench layout were both saved as "studio";
    // a settings file from then keeps its look, and saving writes the new names.
    let s = Settings::parse(
        "theme = studio
layout_style = studio
",
    );
    assert_eq!(s.theme, Theme::Charcoal);
    assert_eq!(s.layout_style, LayoutStyle::Workbench);
    let text = s.to_text();
    assert!(text.contains("theme = charcoal"), "saving writes the new theme name");
    assert!(text.contains("layout_style = workbench"), "saving writes the new layout name");
    // "studio" is the face's word now, so PREF takes it as neither a theme nor a layout.
    let mut t = Settings::default();
    assert!(t.set("theme", "studio").is_err());
    assert!(t.set("layout_style", "studio").is_err());
}
