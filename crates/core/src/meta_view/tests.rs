use super::*;
use crate::meta::Metadata;

fn meta() -> Metadata {
    let mut m = Metadata::default();
    m.set("title", "Rain on glass").unwrap();
    m.set("xmp_creator", "A. Writer").unwrap();
    m.set("xmp_genre", "ambient").unwrap();
    m
}

#[test]
fn filter_matches_name_or_value_ignoring_case() {
    let all = rows(&meta());
    assert!(all.len() >= 18);
    let by_value = filter_rows(all.clone(), "RAIN");
    assert_eq!(by_value.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["title"]);
    let by_name = filter_rows(all.clone(), "genre");
    assert!(by_name.iter().any(|r| r.key == "xmp_genre"), "{:?}", by_name.iter().map(|r| &r.key).collect::<Vec<_>>());
    assert_eq!(filter_rows(all.clone(), "").len(), all.len());
    assert!(filter_rows(all, "zzz-none").is_empty());
}

#[test]
fn filter_reaches_properties_the_panel_does_not_know() {
    let mut m = Metadata::default();
    m.set("xmp:http://example.com/acme/1.0/:mood", "calm").unwrap();
    let hits = filter_rows(rows(&m), "calm");
    assert_eq!(hits.len(), 1);
    assert!(hits[0].key.ends_with(":mood"));
}

#[test]
fn sets_save_load_delete_and_persist() {
    let keys: Vec<String> = Metadata::panel_fields().iter().map(|s| s.to_string()).collect();
    let mut d = DisplaySets::default();
    assert!(d.is_shown("title"));
    d.show_only(Some(vec!["title".into(), "xmp_creator".into()]));
    assert!(!d.is_shown("comment"));
    d.save("tags only", &keys).unwrap();
    d.show_only(None);
    d.save("everything", &keys).unwrap();
    d.load("tags only").unwrap();
    assert_eq!(d.shown.as_deref().unwrap(), ["title", "xmp_creator"]);
    let dir = std::env::temp_dir().join(format!("wavcraft-metaset-{}", std::process::id()));
    let path = dir.join("sub").join("sets.txt");
    d.save_file(&path).unwrap();
    let back = DisplaySets::load_file(&path);
    assert_eq!(back, d);
    assert_eq!(back.sets.len(), 2);
    let mut back = back;
    back.delete("tags only").unwrap();
    assert!(back.active.is_none());
    assert!(back.load("tags only").is_err());
    assert!(back.save("  ", &keys).is_err());
    assert_eq!(DisplaySets::load_file(&dir.join("missing.txt")), DisplaySets::default());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn creator_maps_to_the_aiff_author_chunk_and_back() {
    let m = meta();
    let text = auth_for(&m).unwrap();
    assert_eq!(text, "A. Writer");
    let c = auth_chunk(&text);
    assert_eq!(&c[..4], b"AUTH");
    assert_eq!(u32::from_be_bytes(c[4..8].try_into().unwrap()), 9);
    assert_eq!(c.len(), 8 + 10, "odd size is padded");
    let mut back = Metadata::default();
    assert!(creator_from_auth_into(&mut back, &c[8..8 + 9]).unwrap());
    assert_eq!(back.get("xmp_creator").unwrap(), "A. Writer");
    assert!(!creator_from_auth_into(&mut back, b"Someone Else").unwrap(), "the packet wins");
    assert_eq!(back.get("xmp_creator").unwrap(), "A. Writer");
    assert_eq!(auth_for(&Metadata::default()), None);
}
