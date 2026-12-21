//! Core settings file round-trip, panel layout/visibility, amplitude scale, sync, and language.

use std::path::PathBuf;

use wavcraft_core::settings::Settings;

use super::TempDir;

#[test]
fn the_settings_file_round_trips_and_ignores_what_it_does_not_know() {
    let dir = TempDir::new("file");
    let file = dir.0.join("nested").join("settings.txt");
    assert_eq!(Settings::load(&file), Settings::default(), "a missing file gives the defaults");
    let s = Settings { session_folder: Some(PathBuf::from("/scratch/wavcraft sessions")), ..Settings::default() };
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file), s);
    Settings::default().save(&file).unwrap();
    assert_eq!(Settings::load(&file), Settings::default(), "an empty value is the default");
    let hidden = Settings { hidden_panels: vec!["history".into(), "waveform".into()], ..Settings::default() };
    hidden.save(&file).unwrap();
    assert_eq!(Settings::load(&file), hidden, "hidden panels are remembered");
    assert_eq!(Settings::parse("hidden_panels = history , ,spectral\n").hidden_panels, vec!["history", "spectral"]);
    let meta = Settings { metadata_fields: Some(vec!["name".into(), "size".into()]), ..Settings::default() };
    meta.save(&file).unwrap();
    assert_eq!(Settings::load(&file), meta, "metadata fields are remembered");
    let none = Settings { metadata_fields: Some(vec![]), ..Settings::default() };
    none.save(&file).unwrap();
    assert_eq!(Settings::load(&file), none, "an empty choice is not the default");
    Settings::default().save(&file).unwrap();
    let parsed = Settings::parse("# a comment\nnonsense line\nfuture_key = 3\n  session_folder =  /Volumes/Big/ws  \n");
    assert_eq!(parsed.session_folder, Some(PathBuf::from("/Volumes/Big/ws")));
}

#[test]
fn the_panel_layout_is_kept_in_the_settings_file() {
    use wavcraft_core::panels::{DockSide, Layout};
    let dir = TempDir::new("layout");
    let file = dir.0.join("settings.txt");
    let mut layout = Layout::default();
    layout.move_to("history", DockSide::Bottom, None).unwrap();
    layout.set_size(DockSide::Bottom, 310.0);
    let (panel_layout, zone_sizes) = layout.encode();
    Settings { panel_layout, zone_sizes, ..Settings::default() }.save(&file).unwrap();
    let back = Settings::load(&file);
    assert_eq!(Layout::decode(&back.panel_layout, &back.zone_sizes), layout);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains(
            "panel_layout = left:tools,files,markers;right:rack,playlist,match,findings,transcript;bottom:selection,freq,properties,transport,time,zoom,history*"
        ),
        "{text}"
    );
}

#[test]
fn hiding_the_time_and_selection_view_panels_survives_a_settings_save_and_load() {
    use wavcraft_core::panels::{PanelSet, by_id};
    let dir = TempDir::new("hidden-time-selection");
    let file = dir.0.join("settings.txt");
    assert_eq!(by_id("time").map(|p| p.title), Some("Time"));
    assert_eq!(by_id("selection").map(|p| p.title), Some("Selection/View"));
    let mut set = PanelSet::default();
    assert!(set.set("time", false));
    assert!(set.set("selection", false));
    Settings { hidden_panels: set.hidden_ids(), ..Settings::default() }.save(&file).unwrap();
    let back = PanelSet::from_hidden(&Settings::load(&file).hidden_panels);
    assert!(!back.is_shown("time"), "the Time panel is still hidden after a restart");
    assert!(!back.is_shown("selection"), "Selection/View is still hidden after a restart");
    assert!(back.is_shown("waveform"), "the other panels are still shown");
}

#[test]
fn hiding_the_zoom_panel_survives_a_settings_save_and_load() {
    use wavcraft_core::panels::{PanelSet, by_id};
    let dir = TempDir::new("hidden-zoom");
    let file = dir.0.join("settings.txt");
    assert_eq!(by_id("zoom").map(|p| p.title), Some("Zoom"));
    let mut set = PanelSet::default();
    assert!(set.set("zoom", false));
    Settings { hidden_panels: set.hidden_ids(), ..Settings::default() }.save(&file).unwrap();
    let back = PanelSet::from_hidden(&Settings::load(&file).hidden_panels);
    assert!(!back.is_shown("zoom"), "the Zoom panel is still hidden after a restart");
    assert!(back.is_shown("waveform"), "the other panels are still shown");
}

#[test]
fn the_amplitude_scale_is_saved_and_a_bad_value_is_the_default() {
    use wavcraft_core::AmpScale;
    let dir = TempDir::new("ampscale");
    let file = dir.0.join("settings.txt");
    let s = Settings { amp_scale: AmpScale::Db, ..Settings::default() };
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file).amp_scale, AmpScale::Db);
    assert_eq!(Settings::parse("amp_scale = samples").amp_scale, AmpScale::Samples);
    assert_eq!(Settings::parse("amp_scale = furlongs").amp_scale, AmpScale::default());
}

#[test]
fn sync_options_round_trip_and_default_off() {
    use wavcraft_core::SyncOptions;
    assert_eq!(Settings::parse("").sync, SyncOptions::default());
    let s = Settings { sync: SyncOptions { selection: true, zoom: false, playhead: true }, ..Default::default() };
    assert_eq!(Settings::parse(&s.to_text()), s);
}

#[test]
fn the_language_is_saved_and_read_back_and_unset_means_english() {
    let dir = TempDir::new("language");
    let file = dir.0.join("settings.txt");
    assert_eq!(Settings::load(&file).language, None);
    let s = Settings { language: Some("pseudo".into()), ..Settings::default() };
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file).language.as_deref(), Some("pseudo"));
    Settings::default().save(&file).unwrap();
    assert_eq!(Settings::load(&file).language, None);
}
