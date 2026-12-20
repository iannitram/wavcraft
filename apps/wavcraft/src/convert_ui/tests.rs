use wavcraft_core::convert::ConvertSettings;
use wavcraft_core::dither::{DitherSettings, DitherType, Shaping};
use wavcraft_core::settings::Settings;

use super::state::{ConvertDialog, DITHER_TYPES};

#[test]
fn a4_dialog_defaults_dither_off_triangular_first() {
    let mut d = ConvertDialog::new(44_100, 2);
    assert!(!d.dithering);
    assert_eq!(DITHER_TYPES, [DitherType::Triangular, DitherType::Rectangular]);
    assert_eq!(d.shaping, Shaping::None);

    let Ok(s) = d.settings() else { panic!("the default settings should be usable") };
    let Some(ds) = s.dither else { panic!("the dialog should always give dither settings") };
    assert_eq!(ds.dither, DitherType::None);
    assert_eq!(ds.shaping, Shaping::None);

    d.dithering = true;
    let Ok(s) = d.settings() else { panic!("the settings with dithering on should be usable") };
    let Some(ds) = s.dither else { panic!("the dialog should always give dither settings") };
    assert_eq!(ds.dither, DitherType::Triangular);
    assert_eq!(ds.shaping, Shaping::None);
}

#[test]
fn a4_dialog_keeps_a_preset_seed() {
    let mut d = ConvertDialog::new(44_100, 2);
    let preset =
        ConvertSettings { dither: Some(DitherSettings { dither: DitherType::Rectangular, shaping: Shaping::Light, seed: 7 }), ..Default::default() };
    d.load(&preset);
    let Ok(s) = d.settings() else { panic!("a loaded preset should give usable settings") };
    let Some(ds) = s.dither else { panic!("the dialog should always give dither settings") };
    assert_eq!(ds.seed, 7);
    assert_eq!(ds.dither, DitherType::Rectangular);
    assert_eq!(ds.shaping, Shaping::Light);
    d.dithering = false;
    let Ok(s) = d.settings() else { panic!("the settings with dithering off should be usable") };
    let Some(ds) = s.dither else { panic!("the dialog should always give dither settings") };
    assert_eq!(ds.seed, 7);
    assert_eq!(ds.dither, DitherType::None);
}

/// Remember `d`'s dither choice, save it to a temp file, load it back.
fn saved_and_loaded(d: &ConvertDialog, tag: &str) -> Settings {
    let mut st = Settings::default();
    d.remember(&mut st);
    let path = std::env::temp_dir().join(format!("wavcraft-a4-{tag}-{}.txt", std::process::id()));
    st.save(&path).expect("the test can write a temp settings file");
    let loaded = Settings::load(&path);
    let _ = std::fs::remove_file(&path);
    loaded
}

#[test]
fn a4_dither_on_is_remembered() {
    let mut d = ConvertDialog::new(44_100, 2);
    d.dithering = true;
    d.dither_type = DitherType::Triangular;
    let Ok(s) = d.settings() else { panic!("the settings with dithering on should be usable") };
    let Some(ds) = s.dither else { panic!("the dialog should always give dither settings") };
    assert_eq!(ds.dither, DitherType::Triangular);

    let loaded = saved_and_loaded(&d, "a4-on");
    let mut again = ConvertDialog::new(44_100, 2);
    again.restore(&loaded);
    assert!(again.dithering);
    assert_eq!(again.dither_type, DitherType::Triangular);
    assert_eq!(again.shaping, Shaping::None);
}

#[test]
fn a4_rectangular_and_shaping_are_remembered() {
    let mut d = ConvertDialog::new(44_100, 2);
    d.dithering = true;
    d.dither_type = DitherType::Rectangular;
    d.shaping = Shaping::Light;
    let loaded = saved_and_loaded(&d, "a4-rect");
    let mut again = ConvertDialog::new(44_100, 2);
    again.restore(&loaded);
    assert!(again.dithering);
    assert_eq!(again.dither_type, DitherType::Rectangular);
    assert_eq!(again.shaping, Shaping::Light);

    d.dithering = false;
    let loaded = saved_and_loaded(&d, "a4-rect-off");
    let mut off = ConvertDialog::new(44_100, 2);
    off.restore(&loaded);
    assert!(!off.dithering);
    assert_eq!(off.dither_type, DitherType::Rectangular);
}
