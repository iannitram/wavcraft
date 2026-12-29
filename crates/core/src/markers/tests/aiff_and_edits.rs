//! Unit tests for damaged AIFF marks, edit shifts, moves, picking, and bulk naming.

use super::super::*;

#[test]
fn aiff_mark_foreign_and_damaged_input_gives_points_and_never_panics() {
    // A foreign file: plain named markers are points; an unpaired "[" stays as written.
    let mut body = 3u16.to_be_bytes().to_vec();
    for (id, pos, name) in [(1i16, 10u32, "Cue"), (2, 99_999, "[lonely"), (3, 20, "")] {
        body.extend_from_slice(&id.to_be_bytes());
        body.extend_from_slice(&pos.to_be_bytes());
        body.push(name.len() as u8);
        body.extend_from_slice(name.as_bytes());
        if (name.len() + 1) & 1 == 1 {
            body.push(0);
        }
    }
    let m = Markers::from_aiff_mark(&body, 500);
    assert_eq!(
        m.iter().map(|x| (x.name.as_str(), x.start, x.end)).collect::<Vec<_>>(),
        [("Cue", 10, 10), ("Marker 01", 20, 20), ("[lonely", 500, 500)]
    );
    let good = Markers::from_items(vec![("a".into(), 5, 9), ("b".into(), 20, 20)]).to_aiff_mark();
    for cut in 0..good.len() {
        let _ = Markers::from_aiff_mark(&good[8.min(cut)..cut], 100);
    }
    assert!(Markers::from_aiff_mark(&[255, 255, 0, 1, 0, 0, 0, 0, 200], 10).is_empty());
    assert!(Markers::from_aiff_mark(&[], 10).is_empty());
}

/// Extracts each marker's `(start, end)` sample range.
fn pts(m: &Markers) -> Vec<(u64, u64)> {
    m.iter().map(|x| (x.start, x.end)).collect()
}

#[test]
fn moved_by_covers_each_kind_of_edit() {
    let m = Markers::from_items(vec![("p".into(), 10, 10), ("r".into(), 20, 40), ("q".into(), 60, 60)]);
    assert!(m.moved_by(&Shift::None).is_none());
    assert!(m.moved_by(&Shift::Delete(70..80)).is_none(), "nothing after the range: no new list");
    assert_eq!(pts(&m.moved_by(&Shift::Delete(30..50)).unwrap()), [(10, 10), (20, 30), (40, 40)]);
    assert_eq!(pts(&m.moved_by(&Shift::Delete(10..60)).unwrap()), [(10, 10), (10, 10)], "point at the edge stays; the range is gone");
    assert_eq!(
        pts(&m.moved_by(&Shift::Insert { at: 20, len: 5 }).unwrap()),
        [(10, 10), (20, 45), (65, 65)],
        "a range starting at the insertion stays and grows"
    );
    assert_eq!(pts(&m.moved_by(&Shift::Replace { range: 5..15, len: 2 }).unwrap()), [(12, 32), (52, 52)], "the point inside goes");
    assert_eq!(pts(&m.moved_by(&Shift::Crop(15..50)).unwrap()), [(5, 25)]);
}

#[test]
fn rename_and_move_keep_ids_and_refuse_nonsense() {
    let m = Markers::from_items(vec![("A".into(), 100, 100), ("B".into(), 300, 400), ("C".into(), 900, 900)]);
    let (a, b) = (m.id_at(0).unwrap(), m.id_at(1).unwrap());
    let r = m.with_renamed(a, "  Verse ").unwrap();
    assert_eq!(r.as_slice()[0].name, "Verse");
    assert!(m.with_renamed(a, "A").is_none() && m.with_renamed(a, "  ").is_none() && m.with_renamed(99, "x").is_none());
    // A range keeps its length, a move is held inside the file, and the list stays ordered.
    let mv = m.with_moved(b, 1000, 1200).unwrap();
    assert_eq!(
        mv.as_slice().iter().map(|x| (x.name.as_str(), x.start, x.end)).collect::<Vec<_>>(),
        [("A", 100, 100), ("C", 900, 900), ("B", 1000, 1100)]
    );
    assert_eq!(m.with_moved(b, 5000, 1200).unwrap().as_slice()[2].range(), 1100..1200);
    assert!(m.with_moved(a, 900, 1200).is_none(), "onto another marker's place");
    assert!(m.with_moved(a, 100, 1200).is_none(), "no change");
}

#[test]
fn picking_rows_with_click_ctrl_and_shift() {
    let m = Markers::from_items((0..5).map(|i| (format!("m{i}"), i * 100, i * 100 + if i == 3 { 50 } else { 0 })).collect());
    let mut p = MarkerPick::default();
    p.click(&m, 1, false, false);
    assert_eq!(p.indices(&m), [1]);
    assert_eq!(p.span(&m), Some(100..100));
    p.click(&m, 3, false, true);
    assert_eq!(p.indices(&m), [1, 3]);
    assert_eq!(p.span(&m), Some(100..350));
    p.click(&m, 1, false, true);
    assert_eq!(p.indices(&m), [3], "ctrl toggles off");
    p.click(&m, 0, false, false);
    p.click(&m, 2, true, false);
    assert_eq!(p.indices(&m), [0, 1, 2], "shift picks the rows between");
    p.click(&m, 4, true, true);
    assert_eq!(p.indices(&m), [0, 1, 2, 3, 4]);
    p.click(&m, 9, false, false);
    assert_eq!(p.indices(&m).len(), 5, "a row that is not there changes nothing");
    assert!(MarkerPick::default().span(&m).is_none());
}

/// A `cue ` body of `count` points with ids from 1, at frame `id`.
fn cue_body(count: u32) -> Vec<u8> {
    let mut cue = count.to_le_bytes().to_vec();
    for id in 1..=count {
        for word in [id, id, u32::from_le_bytes(*b"data"), 0, 0, id] {
            cue.extend_from_slice(&word.to_le_bytes());
        }
    }
    cue
}

/// A `labl` sub-chunk.
fn labl(id: u32, name: &str) -> Vec<u8> {
    let mut body = id.to_le_bytes().to_vec();
    body.extend_from_slice(name.as_bytes());
    body.resize(body.len().next_multiple_of(2) + 2, 0);
    [&b"labl"[..], &(body.len() as u32).to_le_bytes(), &body].concat()
}

#[test]
fn a_file_full_of_unnamed_markers_reads_at_once() {
    // Naming them one by one against the whole list took hours for this many.
    let marks = Markers::from_wav_chunks(&cue_body(100_000), &[], u64::MAX);
    assert_eq!(marks.len(), 100_000);
    assert_eq!(marks.as_slice()[0].name, "Marker 01");
    assert_eq!(marks.as_slice()[99_999].name, "Marker 100000");
}

#[test]
fn unnamed_markers_skip_the_names_taken_before_them() {
    let list = [&b"adtl"[..], &labl(1, "Marker 02"), &labl(3, ""), &labl(3, "Verse"), &labl(3, "Later"), &labl(5, "Marker 01")].concat();
    let marks = Markers::from_wav_chunks(&cue_body(6), &[&list], u64::MAX);
    let names: Vec<&str> = marks.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Marker 02", "Marker 01", "Verse", "Marker 03", "Marker 01", "Marker 04"]);
}

#[test]
fn aiff_ranges_pair_with_the_next_end_of_the_same_name() {
    let mut body = 7u16.to_be_bytes().to_vec();
    for (pos, name) in [(10u32, "]a"), (20, "[a"), (5, "]a"), (30, "]b"), (40, "]a"), (50, "[a"), (60, "")] {
        body.extend_from_slice(&[0, 1]);
        body.extend_from_slice(&pos.to_be_bytes());
        body.push(name.len() as u8);
        body.extend_from_slice(name.as_bytes());
        if name.len() % 2 == 0 {
            body.push(0);
        }
    }
    let marks = Markers::from_aiff_mark(&body, u64::MAX);
    let got: Vec<(&str, u64, u64)> = marks.iter().map(|m| (m.name.as_str(), m.start, m.end)).collect();
    assert_eq!(got, [("]a", 5, 5), ("]a", 10, 10), ("a", 20, 40), ("]b", 30, 30), ("[a", 50, 50), ("Marker 01", 60, 60)]);
}
