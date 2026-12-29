//! Locked tests for persisting dither settings (`a4c_`).

use super::*;

// ---- wav-c-12-c: Settings remember dither ----

const HEAD: &str = concat!(
    "# WavCraft settings. One `key = value` per line.\n",
    "# session_folder: where opened files are kept while you work on them (empty: the default).\n",
    "session_folder = \n",
);
const HIDDEN_LINES: &str = "# hidden_panels: ids of panels hidden in the Window menu, comma separated (empty: all shown).\nhidden_panels = history\n";
const DITHER_LINES: &str = "# dither: dither when reducing bit depth, on or off (off by default, as in Audition).\ndither = on\n";

#[test]
fn a4c_dither_on_is_written_last() {
    let on = Settings { dither: true, ..Settings::default() };
    assert_eq!(on.to_text(), format!("{HEAD}{DITHER_LINES}"));
    let both = Settings { dither: true, hidden_panels: vec!["history".into()], ..Settings::default() };
    assert_eq!(both.to_text(), format!("{HEAD}{HIDDEN_LINES}{DITHER_LINES}"));
}

#[test]
fn a4c_dither_off_keeps_the_old_file_format() {
    assert!(!Settings::default().dither);
    assert_eq!(Settings::default().to_text(), HEAD);
    assert_eq!(Settings::parse("dither = on\n").to_text().matches("dither = on").count(), 1);
}

#[test]
fn a4c_only_on_turns_dither_on() {
    assert!(Settings::parse("dither = on\n").dither);
    assert!(Settings::parse("dither=on").dither);
    assert!(Settings::parse("  dither   =   on  \n").dither);
    assert!(!Settings::parse("dither = off\n").dither);
    assert!(!Settings::parse("dither = yes\n").dither);
    assert!(!Settings::parse("dither = ON\n").dither);
    assert!(!Settings::parse("dither = on\ndither = off\n").dither, "the last line wins");
    assert!(!Settings::parse("").dither);
}

#[test]
fn a4c_dither_survives_save_and_load() {
    let dir = TempDir::new("c-file");
    let file = dir.0.join("settings.txt");
    let s = Settings { dither: true, session_folder: Some(PathBuf::from("/w-new")), ..Settings::default() };
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file), s);
}

#[test]
fn a4c_type_and_shaping_are_written_only_when_not_default() {
    const TYPE_LINES: &str = "# dither_type, dither_shaping: the Convert Sample Type dither type (triangular or rectangular; default triangular) and noise shaping (none, light or strong; default none), written only when not the default.\ndither_type = rectangular\ndither_shaping = light\n";
    let both = Settings { dither: true, dither_type: DitherType::Rectangular, dither_shaping: Shaping::Light, ..Settings::default() };
    assert_eq!(both.to_text(), format!("{HEAD}{DITHER_LINES}{TYPE_LINES}"));
    assert_eq!(Settings::default().to_text(), HEAD);

    let strong = Settings { dither_shaping: Shaping::Strong, ..Settings::default() };
    let text = strong.to_text();
    assert!(text.lines().any(|l| l == "dither_shaping = strong"));
    assert!(text.lines().all(|l| !l.starts_with("dither_type =")), "the default type is not written");
}

#[test]
fn a4c_type_and_shaping_survive_save_and_load_and_bad_values_are_ignored() {
    let dir = TempDir::new("c-type");
    let file = dir.0.join("settings.txt");
    let s = Settings { dither: true, dither_type: DitherType::Rectangular, dither_shaping: Shaping::Strong, ..Settings::default() };
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file), s);

    assert_eq!(Settings::parse("dither_type = none\n").dither_type, DitherType::Triangular);
    assert_eq!(Settings::parse("dither_shaping = loud\n").dither_shaping, Shaping::None);
    assert_eq!(Settings::parse("dither = on\n").dither_type, DitherType::Triangular, "old files still work");
}
