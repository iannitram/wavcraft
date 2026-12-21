//! Ramp oracle acceptance tests across delete, cut, silence, paste, crop, and replace-range edits.

use std::ops::Range;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{self, ChannelMask, PasteAt};
use wavcraft_testkit::{RAMP, ramp_value};

use super::{NONE, content, kit, load};

/// Test 1 on the `ramp` file: every edit at the start, middle and end, across block edges, a
/// 1-frame range and the whole file, crossfades 0, against the ramp's own formula.
#[test]
fn edits_on_the_ramp_match_the_model() {
    let doc = load(&kit().join(RAMP));
    let len = doc.len_frames();
    let model: Vec<f32> = (0..len).map(|n| ramp_value(n) as f32 / 32_768.0).collect();
    assert_eq!(content(&doc)[0], model.iter().map(|x| x.to_bits()).collect::<Vec<_>>());
    let b = 65_536u64;
    let ranges: Vec<Range<u64>> =
        vec![0..10_000, 200_000..260_000, len - 10_000..len, b - 100..b + 100, b..3 * b, 2 * b - 1..2 * b + 1, 12_345..12_346, len - 1..len, 0..len];
    let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<u32>>();
    let clip = edit::copy(&doc, 1_000..70_000, ChannelMask::ALL).unwrap();
    let clip_model = model[1_000..70_000].to_vec();
    for r in ranges {
        let ru = r.start as usize..r.end as usize;
        let mut m = model.clone();
        m.drain(ru.clone());
        assert_eq!(content(&edit::delete(&doc, r.clone(), ChannelMask::ALL, NONE).unwrap().state)[0], bits(&m), "delete {r:?}");
        let (ed, c) = edit::cut(&doc, r.clone(), ChannelMask::ALL, NONE).unwrap();
        assert_eq!(content(&ed.state)[0], bits(&m), "cut {r:?}");
        let mut cm = vec![f32::NAN; c.len_frames() as usize];
        c.read(0, 0, &mut cm).unwrap();
        assert_eq!(bits(&cm), bits(&model[ru.clone()]), "cut clip {r:?}");

        let mut m = model.clone();
        m[ru.clone()].fill(0.0);
        assert_eq!(content(&edit::silence(&doc, r.clone(), ChannelMask::ALL, NONE).unwrap().state)[0], bits(&m), "silence {r:?}");

        let mut m = model.clone();
        m.splice(ru.clone(), clip_model.iter().copied());
        assert_eq!(
            content(&edit::paste(&doc, PasteAt::Replace(r.clone()), &clip, ChannelMask::ALL, NONE).unwrap().state)[0],
            bits(&m),
            "paste over {r:?}"
        );

        let mut m = model.clone();
        m.splice(ru.start..ru.start, clip_model.iter().copied());
        assert_eq!(
            content(&edit::paste(&doc, PasteAt::Insert(r.start), &clip, ChannelMask::ALL, NONE).unwrap().state)[0],
            bits(&m),
            "paste at {r:?}"
        );

        let mut m = model.clone();
        m.splice(ru.end..ru.end, std::iter::repeat_n(0.0, 1_001));
        assert_eq!(content(&edit::insert_silence(&doc, r.end, 1_001, NONE).unwrap().state)[0], bits(&m), "insert silence {r:?}");

        let m = model[ru.clone()].to_vec();
        if !r.is_empty() {
            assert_eq!(content(&edit::crop(&doc, r.clone(), ChannelMask::ALL, NONE).unwrap().state)[0], bits(&m), "crop {r:?}");
        }

        let m: Vec<f32> = model.iter().enumerate().map(|(i, x)| if ru.contains(&i) { x * 0.5 } else { *x }).collect();
        let ed = edit::replace_range(&doc, r.clone(), ChannelMask::ALL, "Gain", NONE, &AtomicBool::new(false), |_, i, o| {
            for (a, b) in i[0].iter().zip(o[0].iter_mut()) {
                *b = a * 0.5;
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(content(&ed.state)[0], bits(&m), "replace {r:?}");
    }
}
