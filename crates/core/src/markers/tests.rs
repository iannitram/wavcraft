//! Unit tests for marker ordering, clamping, WAV cue/note chunks, and AIFF MARK.

use super::*;

mod aiff_and_edits;

#[test]
fn markers_stay_ordered_and_navigation_skips_the_frame_itself() {
    let m = Markers::new().with_added(500..500, None).unwrap().with_added(100..200, None).unwrap().with_added(900..900, Some("End")).unwrap();
    let starts: Vec<u64> = m.iter().map(|x| x.start).collect();
    assert_eq!(starts, [100, 500, 900]);
    assert_eq!(m.as_slice()[0].name, "Marker 02");
    assert_eq!(m.next_after(100), Some(500));
    assert_eq!(m.next_after(900), None);
    assert_eq!(m.prev_before(500), Some(100));
    assert_eq!(m.prev_before(100), None);
    assert!(m.with_added(500..500, None).is_none(), "the same place twice");
    assert!(m.as_slice()[0].range() == (100..200) && !m.as_slice()[0].is_point() && m.as_slice()[1].is_point());
}

#[test]
fn clamping_holds_positions_inside_the_length() {
    let m = Markers::new().with_added(10..10, None).unwrap().with_added(50..90, None).unwrap();
    assert!(m.clamped(100).is_none());
    let c = m.clamped(60).unwrap();
    assert_eq!(c.as_slice()[1].range(), 50..60);
}

#[test]
fn wav_chunks_round_trip_points_ranges_names_and_unicode() {
    let m = Markers::from_items(vec![("Intro".into(), 0, 0), ("Café ünï".into(), 1000, 4000), ("odd".into(), 77, 77)]);
    let bytes = m.to_wav_chunks();
    assert_eq!(bytes.len() % 2, 0);
    assert_eq!(&bytes[..4], b"cue ");
    let cue_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let cue = &bytes[8..8 + cue_len];
    let list_at = 8 + cue_len + (cue_len & 1);
    assert_eq!(&bytes[list_at..list_at + 4], b"LIST");
    let list_len = u32::from_le_bytes(bytes[list_at + 4..list_at + 8].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), list_at + 8 + list_len + (list_len & 1));
    let list = &bytes[list_at + 8..list_at + 8 + list_len];
    assert_eq!(&list[..4], b"adtl");
    let back = Markers::from_wav_chunks(cue, &[list], 10_000);
    let view = |m: &Markers| m.iter().map(|x| (x.name.clone(), x.start, x.end)).collect::<Vec<_>>();
    assert_eq!(view(&back), view(&m));
    assert!(Markers::new().to_wav_chunks().is_empty());
}

#[test]
fn damaged_or_foreign_marker_chunks_give_what_can_be_read_and_never_panic() {
    // A cue point with no label gets a default name; a position past the end is held to it.
    let mut cue = 2u32.to_le_bytes().to_vec();
    for (id, off) in [(5u32, 10u32), (6, 99_999)] {
        cue.extend_from_slice(&id.to_le_bytes());
        cue.extend_from_slice(&off.to_le_bytes());
        cue.extend_from_slice(b"data");
        cue.extend_from_slice(&[0; 8]);
        cue.extend_from_slice(&off.to_le_bytes());
    }
    let m = Markers::from_wav_chunks(&cue, &[], 500);
    assert_eq!(m.iter().map(|x| (x.start, x.end)).collect::<Vec<_>>(), [(10, 10), (500, 500)]);
    assert_eq!(m.as_slice()[0].name, "Marker 01");
    // Every truncation of a good pair of chunks, and a count that lies, is survived.
    let good = Markers::from_items(vec![("a".into(), 5, 9), ("b".into(), 20, 20)]).to_wav_chunks();
    for cut in 0..good.len() {
        let _ = Markers::from_wav_chunks(&good[8..cut.max(8)], &[&good[cut..]], 100);
        let _ = Markers::from_wav_chunks(&good[..cut], &[&good[..cut]], 100);
    }
    assert!(Markers::from_wav_chunks(&[255, 255, 255, 255], &[b"adtl\xff\xff\xff\xffabcd"], 10).is_empty());
    assert!(Markers::from_wav_chunks(&[], &[], 10).is_empty());
}

#[test]
fn merge_makes_one_range_and_refuses_what_it_cannot() {
    let mut m = Markers::from_items(vec![("A".into(), 100, 100), ("B".into(), 300, 400), ("C".into(), 900, 900)]);
    let (a, b, c) = (m.id_at(0).unwrap(), m.id_at(1).unwrap(), m.id_at(2).unwrap());
    m = m.with_description(b, "second").unwrap().with_description(c, "third").unwrap().with_color(a, 3).unwrap();
    let r = m.merged(&[c, a]).unwrap();
    assert_eq!(r.len(), 2);
    let x = &r.as_slice()[0];
    assert_eq!((x.id, x.name.as_str(), x.range(), x.color, x.description.as_str()), (a, "A + C", 100..900, 3, "third"), "list order, not pick order");
    assert_eq!(r.as_slice()[1].name, "B", "the others are untouched");
    assert!(m.merged(&[a]).is_none() && m.merged(&[a, 99]).is_none() && m.merged(&[]).is_none(), "needs two that exist");
    let all = m.merged(&[a, b, c]).unwrap();
    assert_eq!((all.len(), all.as_slice()[0].name.as_str(), all.as_slice()[0].description.as_str()), (1, "A + B + C", "second / third"));
    // Two points merge to a range; a merged extent another marker holds is refused.
    let twin = Markers::from_items(vec![("A".into(), 100, 100), ("B".into(), 300, 300), ("X".into(), 100, 300)]);
    let id = |n: &str| twin.iter().find(|m| m.name == n).unwrap().id;
    let r = twin.merged(&[id("A"), id("B")]);
    assert!(r.is_none(), "X already spans 100..300");
    assert_eq!(twin.merged(&[id("A"), id("X")]).unwrap().len(), 2, "A and X merge to 100..300 and nothing else holds it");
}

#[test]
fn colour_and_description_edits() {
    let m = Markers::from_items(vec![("A".into(), 1, 1)]);
    let a = m.id_at(0).unwrap();
    assert_eq!(m.with_color(a, 2).unwrap().as_slice()[0].color, 2);
    assert!(m.with_color(a, 0).is_none() && m.with_color(a, 7).is_none() && m.with_color(9, 1).is_none());
    assert!(m.with_description(a, "").is_none() && m.with_description(a, "x").is_some());
}

#[test]
fn descriptions_round_trip_in_the_wav_note_chunk() {
    let mut m = Markers::from_items(vec![("Intro".into(), 0, 0), ("Verse".into(), 1000, 4000), ("Plain".into(), 5000, 5000)]);
    let (i0, i1) = (m.id_at(0).unwrap(), m.id_at(1).unwrap());
    m = m.with_description(i0, "Count in \u{2013} caf\u{e9}").unwrap().with_description(i1, "two\nlines").unwrap();
    let bytes = m.to_wav_chunks();
    let cue_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let list_at = 8 + cue_len + (cue_len & 1);
    let list_len = u32::from_le_bytes(bytes[list_at + 4..list_at + 8].try_into().unwrap()) as usize;
    let back = Markers::from_wav_chunks(&bytes[8..8 + cue_len], &[&bytes[list_at + 8..list_at + 8 + list_len]], 10_000);
    let view = |m: &Markers| m.iter().map(|x| (x.name.clone(), x.start, x.end, x.description.clone())).collect::<Vec<_>>();
    assert_eq!(view(&back), view(&m));
    assert!(back.as_slice()[2].description.is_empty());
}

#[test]
fn aiff_mark_round_trips_points_and_ranges() {
    let m = Markers::from_items(vec![
        ("Intro".into(), 0, 0),
        ("Caf\u{e9}".into(), 1000, 4000),
        ("odd".into(), 77, 77),
        ("Same".into(), 2000, 2500),
        ("Same".into(), 2100, 2200),
    ]);
    let bytes = m.to_aiff_mark();
    assert_eq!(&bytes[..4], b"MARK");
    assert_eq!(bytes.len() % 2, 0);
    let len = u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), 8 + len + (len & 1));
    assert_eq!(u16::from_be_bytes(bytes[8..10].try_into().unwrap()), 8, "five markers, three of them ranges: 8 entries");
    let back = Markers::from_aiff_mark(&bytes[8..8 + len], 10_000);
    let view = |m: &Markers| m.iter().map(|x| (x.name.clone(), x.start, x.end)).collect::<Vec<_>>();
    assert_eq!(view(&back), view(&m));
    assert!(Markers::new().to_aiff_mark().is_empty());
}
