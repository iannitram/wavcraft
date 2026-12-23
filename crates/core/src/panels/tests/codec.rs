//! Unit tests for layout settings encoding/decoding, text commands, and layout reports.

use super::super::*;
use super::all;

#[test]
fn the_layout_round_trips_through_the_settings_text() {
    let mut l = Layout::default();
    l.move_to("history", DockSide::Bottom, None).unwrap();
    l.move_to("selection", DockSide::Left, None).unwrap();
    assert!(l.set_size(DockSide::Bottom, 300.0));
    assert!(!l.set_size(DockSide::Bottom, 300.4));
    l.toggle_maximize("history");
    let (tabs, sizes) = l.encode();
    assert_eq!(
        tabs,
        "left:tools,files,markers,selection*;right:rack,playlist,match,findings,transcript;bottom:freq,properties,transport,time,zoom,history*"
    );
    assert_eq!(sizes, "left:220,right:240,bottom:300");
    let back = Layout::decode(&tabs, &sizes);
    l.restore();
    assert_eq!(back, l, "the maximised panel is not kept");
}

#[test]
fn decoding_ignores_nonsense_and_places_missing_panels() {
    let l = Layout::decode("left:waveform,history,history,gone;moon:selection;right:", "left:5,bottom:abc,right:nan,x:1");
    let set = all();
    assert_eq!(l.visible(DockSide::Left, &set), vec!["history", "tools", "files", "markers"]);
    assert_eq!(
        l.visible(DockSide::Right, &set),
        vec!["rack", "playlist", "match", "findings", "transcript"],
        "the missing panels return to their default zone"
    );
    assert_eq!(l.zone_of("selection"), Some(DockSide::Bottom), "the missing panel returns to its default zone");
    assert_eq!(l.active_in(DockSide::Bottom, &set), Some("selection"));
    assert_eq!(l.size(DockSide::Left), Some(220.0), "out of range: default");
    assert_eq!(Layout::decode("", ""), Layout::default());
    assert_eq!(Layout::decode("garbage", ",,"), Layout::default());
}

#[test]
fn commands_move_maximise_and_close() {
    let (mut l, mut set) = (Layout::default(), all());
    l.apply_command(&mut set, "move history bottom").unwrap();
    assert_eq!(l.zone_of("history"), Some(DockSide::Bottom));
    assert!(l.apply_command(&mut set, "move history moon").is_err());
    assert!(l.apply_command(&mut set, "move waveform left").is_err());
    assert!(l.apply_command(&mut set, "move history").is_err());
    l.apply_command(&mut set, "maximize history").unwrap();
    assert_eq!(l.maximized(&set), Some("history"));
    l.apply_command(&mut set, "close history").unwrap();
    assert!(!set.is_shown("history"));
    assert_eq!(l.maximized(&set), None);
    l.apply_command(&mut set, "move history left").unwrap();
    assert!(set.is_shown("history"), "moving a closed panel opens it there");
    assert!(l.apply_command(&mut set, "close nope").is_err());
    assert!(l.apply_command(&mut set, "dance").is_err());
}

#[test]
fn the_report_names_zones_tabs_and_the_maximised_panel() {
    let (mut l, mut set) = (Layout::default(), all());
    assert_eq!(
        l.report(&set),
        "zone.left=tools,files,markers zone.right=rack,history,playlist,match,findings,transcript zone.bottom=selection,freq,properties,transport,time,zoom zone.center=editor,waveform,spectral size.left=220 size.right=240 size.bottom=180 front.left=files front.right=rack front.bottom=selection maximized=- floating=-"
    );
    l.apply_command(&mut set, "move selection left").unwrap();
    l.apply_command(&mut set, "maximize selection").unwrap();
    assert!(l.report(&set).starts_with("zone.left=tools,files,markers,selection zone.right=rack,history,playlist,match,findings,transcript "));
    assert!(l.report(&set).contains("maximized=selection"));
}
