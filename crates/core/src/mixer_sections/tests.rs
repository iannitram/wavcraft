use super::*;

#[test]
fn default_shows_all_four() {
    let s = MixerSections::default();
    assert_eq!(s, MixerSections::all_shown());
    assert_eq!(s.shown_count(), 4);
    assert_eq!(s.shown(), MixerSection::ALL.to_vec());
}

#[test]
fn toggle_returns_new_state_and_flips_only_that_section() {
    let mut s = MixerSections::default();
    assert!(!s.toggle(MixerSection::Sends));
    assert!(!s.is_shown(MixerSection::Sends));
    assert!(s.is_shown(MixerSection::Eq));
    assert!(s.is_shown(MixerSection::Effects));
    assert!(s.is_shown(MixerSection::Io));
    assert!(s.toggle(MixerSection::Sends));
    assert_eq!(s, MixerSections::all_shown());
}

#[test]
fn set_shown_is_idempotent() {
    let mut s = MixerSections::default();
    s.set_shown(MixerSection::Eq, false);
    s.set_shown(MixerSection::Eq, false);
    assert_eq!(s.shown(), vec![MixerSection::Effects, MixerSection::Sends, MixerSection::Io]);
    s.set_shown(MixerSection::Eq, true);
    s.set_shown(MixerSection::Eq, true);
    assert_eq!(s, MixerSections::all_shown());
}

#[test]
fn shown_keeps_the_fixed_order() {
    let mut s = MixerSections::none_shown();
    s.set_shown(MixerSection::Io, true);
    s.set_shown(MixerSection::Eq, true);
    s.set_shown(MixerSection::Sends, true);
    assert_eq!(s.shown(), vec![MixerSection::Eq, MixerSection::Sends, MixerSection::Io]);
    assert_eq!(s.shown_count(), 3);
}

#[test]
fn from_id_ignores_case_and_spaces() {
    assert_eq!(MixerSection::from_id(" IO "), Some(MixerSection::Io));
    assert_eq!(MixerSection::from_id("Sends"), Some(MixerSection::Sends));
    assert_eq!(MixerSection::from_id("mixer"), None);
    assert_eq!(MixerSection::from_id("i/o"), None);
    assert_eq!(MixerSection::from_id(""), None);
}

#[test]
fn ids_and_labels_are_fixed() {
    let ids: Vec<&str> = MixerSection::ALL.into_iter().map(MixerSection::id).collect();
    assert_eq!(ids, vec!["eq", "effects", "sends", "io"]);
    let labels: Vec<&str> = MixerSection::ALL.into_iter().map(MixerSection::label).collect();
    assert_eq!(labels, vec!["EQ", "Effects", "Sends", "I/O"]);
}

#[test]
fn to_text_lists_shown_in_order() {
    let mut s = MixerSections::all_shown();
    assert_eq!(s.to_text(), "eq,effects,sends,io");
    s.set_shown(MixerSection::Eq, false);
    assert_eq!(s.to_text(), "effects,sends,io");
    assert_eq!(MixerSections::none_shown().to_text(), "none");
}

#[test]
fn from_text_round_trips_every_choice() {
    for mask in 0u8..16 {
        let mut s = MixerSections::none_shown();
        for (i, section) in MixerSection::ALL.into_iter().enumerate() {
            s.set_shown(section, (mask >> i) & 1 == 1);
        }
        assert_eq!(MixerSections::from_text(&s.to_text()), Ok(s));
    }
}

#[test]
fn from_text_ignores_case_spaces_and_repeats() {
    let s = MixerSections::from_text(" EQ , sends,eq ");
    assert_eq!(s.map(MixerSections::shown), Ok(vec![MixerSection::Eq, MixerSection::Sends]));
    assert_eq!(MixerSections::from_text(" NONE "), Ok(MixerSections::none_shown()));
}

#[test]
fn from_text_refuses_bad_text() {
    assert_eq!(MixerSections::from_text(""), Err("a section list is empty: write none to hide every section".to_string()));
    assert_eq!(MixerSections::from_text("   "), Err("a section list is empty: write none to hide every section".to_string()));
    assert_eq!(MixerSections::from_text("eq,,io"), Err("a section list has an empty item".to_string()));
    assert_eq!(MixerSections::from_text("eq, ,io"), Err("a section list has an empty item".to_string()));
    assert_eq!(MixerSections::from_text("eq,mixer"), Err("unknown mixer section \"mixer\": use eq, effects, sends or io".to_string()));
    assert_eq!(MixerSections::from_text("none,eq"), Err("unknown mixer section \"none\": use eq, effects, sends or io".to_string()));
}
