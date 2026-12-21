//! WAV bit-identical round-trips across sample types, edited documents, bit depths, and progress.

use wavcraft_core::actions::{ActionId, Editor};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::save::{SampleType, save_wav};
use wavcraft_core::store::BLOCK_FRAMES;

use super::{RATE, TempDir, bits, content, doc_from, exact, float_data, reopen};

#[test]
fn t1_round_trip_is_bit_identical_for_each_sample_type() {
    let t = TempDir::new("round");
    let frames = 2 * BLOCK_FRAMES + 123;
    for (ty, data) in [(SampleType::Int16, exact(16, frames)), (SampleType::Int24, exact(24, frames)), (SampleType::Float32, float_data(frames))] {
        let doc = doc_from(&t.0.join(format!("{ty:?}-store")), &data);
        let path = t.0.join(format!("{ty:?}.wav"));
        save_wav(&doc, &path, ty, &mut |_| {}).unwrap();
        let back = reopen(&path, &t.0.join("sessions"));
        assert_eq!((back.sample_rate(), back.channel_count(), back.len_frames()), (RATE, 2, frames as u64), "{ty:?}");
        assert_eq!(bits(&content(&back)), bits(&data), "{ty:?} bit for bit");
        assert_eq!(SampleType::for_source(back.source()), ty, "{ty:?}: a save keeps the type it was opened with");
    }
}

#[test]
fn t2_t3_edits_then_save_equal_the_model() {
    let t = TempDir::new("edits");
    let data = exact(16, 3 * BLOCK_FRAMES);
    let mut e = Editor::new(History::new(doc_from(&t.0.join("store"), &data), u64::MAX));
    e.crossfades = Crossfades::NONE;
    let mut model = data.clone();
    // Delete 1 s, across a block edge.
    let a = BLOCK_FRAMES - 1000;
    e.run(ActionId::Delete, a as u64..(a + RATE as usize) as u64).unwrap();
    model.iter_mut().for_each(|c| {
        c.drain(a..a + RATE as usize);
    });
    // Silence across the next edge, then cut and paste a piece back at the start.
    let s = BLOCK_FRAMES + 500;
    e.run(ActionId::Silence, (s - 700) as u64..(s + 700) as u64).unwrap();
    model.iter_mut().for_each(|c| c[s - 700..s + 700].fill(0.0));
    e.run(ActionId::Cut, 10_000..12_000).unwrap();
    let piece: Vec<Vec<f32>> = model.iter_mut().map(|c| c.drain(10_000..12_000).collect()).collect();
    e.run(ActionId::Paste, 0..0).unwrap();
    model.iter_mut().zip(piece).for_each(|(c, p)| {
        c.splice(0..0, p);
    });
    let path = t.0.join("edited.wav");
    save_wav(e.history.current(), &path, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!(bits(&content(&reopen(&path, &t.0.join("sessions")))), bits(&model));
}

#[test]
fn t4_sixteen_to_twentyfour_to_sixteen_is_bit_identical() {
    let t = TempDir::new("depths");
    let data = exact(16, BLOCK_FRAMES + 77);
    let doc = doc_from(&t.0.join("store"), &data);
    let (p24, p16) = (t.0.join("a24.wav"), t.0.join("b16.wav"));
    save_wav(&doc, &p24, SampleType::Int24, &mut |_| {}).unwrap();
    let mid = reopen(&p24, &t.0.join("s1"));
    save_wav(&mid, &p16, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!(bits(&content(&reopen(&p16, &t.0.join("s2")))), bits(&data));
}

#[test]
fn progress_runs_to_one() {
    let t = TempDir::new("progress");
    let doc = doc_from(&t.0.join("store"), &exact(16, 2 * BLOCK_FRAMES + 1));
    let mut seen = Vec::new();
    save_wav(&doc, &t.0.join("p.wav"), SampleType::Int16, &mut |p| seen.push(p)).unwrap();
    assert_eq!(seen.len(), 3);
    assert!(seen.windows(2).all(|w| w[1] > w[0]));
    assert_eq!(seen.last().copied(), Some(1.0));
}
