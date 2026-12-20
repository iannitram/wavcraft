use crate::chanmap::ChannelMap;

use super::*;

fn v(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn hw(out: Option<&str>, buf: Option<u32>, map: &str) -> Hardware {
    Hardware { output_device: out.map(String::from), buffer_frames: buf, output_map: ChannelMap::parse(map).unwrap(), ..Hardware::default() }
}

#[test]
fn the_key_ignores_order_and_duplicates_but_not_membership() {
    let a = setup_key(&v(&["Speakers", "USB"]), &v(&["Mic"]));
    assert_eq!(a, setup_key(&v(&["Mic", "USB"]), &v(&["Speakers", "Mic"])));
    assert_ne!(a, setup_key(&v(&["Speakers"]), &v(&["Mic"])));
    assert_eq!(a.len(), 16);
}

#[test]
fn the_first_setup_adopts_the_current_settings() {
    let mut s = ProfileStore::default();
    let cur = hw(Some("Speakers"), Some(256), "1:2");
    let (o, got) = s.activate(&v(&["Speakers"]), &[], &cur);
    assert_eq!(o, Outcome::Adopted);
    assert_eq!(got, cur);
    assert_eq!(s.profiles.len(), 1);
}

#[test]
fn moving_between_setups_restores_each_ones_settings() {
    let mut s = ProfileStore::default();
    let (internal, both) = (v(&["Speakers"]), v(&["Speakers", "USB"]));
    let a = hw(Some("Speakers"), Some(512), "");
    s.activate(&internal, &[], &a);
    // Plug in the interface: a new setup starts from the defaults; the user configures it.
    let (o, got) = s.activate(&both, &[], &a);
    assert_eq!((o, got), (Outcome::NewSetup, Hardware::default()));
    let b = hw(Some("USB"), Some(64), "1:3,2:4");
    // Unplug: the internal settings come back, the interface's were saved.
    let (o, got) = s.activate(&internal, &[], &b);
    assert_eq!((o, got), (Outcome::Restored, a.clone()));
    let (o, got) = s.activate(&both, &[], &a);
    assert_eq!((o, got), (Outcome::Restored, b));
    assert_eq!(s.activate(&both, &[], &hw(Some("USB"), Some(64), "1:3,2:4")).0, Outcome::Unchanged);
}

#[test]
fn a_stored_device_that_is_missing_falls_back_to_the_system_default() {
    let mut s = ProfileStore::default();
    let key_set = v(&["Speakers"]);
    s.activate(&key_set, &[], &Hardware::default());
    s.remember(&hw(Some("Ghost"), Some(128), ""));
    s.active = None;
    let (o, got) = s.activate(&key_set, &[], &Hardware::default());
    assert_eq!(o, Outcome::RestoredWithFallback);
    assert_eq!((got.output_device, got.buffer_frames), (None, Some(128)));
}

#[test]
fn the_file_round_trips() {
    let mut s = ProfileStore::default();
    s.activate(&v(&["A"]), &v(&["M"]), &hw(Some("A"), Some(256), "1:2"));
    s.activate(&v(&["A", "B"]), &[], &hw(Some("A"), Some(256), "1:2"));
    s.remember(&Hardware { input_device: Some("M".into()), ..hw(Some("B"), None, "1:3") });
    let back = ProfileStore::parse(&s.to_text());
    assert_eq!(back, s);
}
