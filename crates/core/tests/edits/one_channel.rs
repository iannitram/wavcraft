//! Single-channel Crop and Paste semantics (in-place silence/overwrite and past-EOF growth).

use wavcraft_core::doc::edit::{self, Change, ChannelMask, Crossfades, PasteAt};

use super::{Model, NONE, TempDir, bits, check, content, data, doc_from, fade_spans, store};

/// One channel active (Audition 26.5.0.82, `plan/tasks/audition-check.md`, 2026-10-16 Result,
/// item 4a): Crop of one channel of a stereo document, at the start, middle and end, silences
/// everything outside the range in that channel, keeps the length, and leaves the other channel
/// byte-identical (the same `Arc`).
#[test]
fn one_channel_crop_silences_outside_and_keeps_the_length() {
    let dir = TempDir::new("crop1");
    let s = store(&dir.0.join("s"), 1 << 20);
    let frames = 20_000usize;
    let len = frames as u64;
    let start = data(2, frames, 31);
    let doc = doc_from(&s, &start, 3_000);
    for ch in 0..2 {
        let other = 1 - ch;
        for r in [0..3_000u64, 8_000..12_000, 17_000..len, 0..1, len - 1..len] {
            let ru = r.start as usize..r.end as usize;
            let what = format!("crop {r:?} channel {ch}");
            let ed = edit::crop(&doc, r.clone(), ChannelMask::only(ch), NONE).unwrap();
            assert_eq!(ed.label, edit::CROP_AUDIO);
            assert_eq!(ed.change, Change::SameLength { range: 0..len, channels: ChannelMask::only(ch) }, "{what}");
            assert_eq!(ed.state.len_frames(), len, "{what}");
            assert!(std::sync::Arc::ptr_eq(&ed.state.channels()[other], &doc.channels()[other]), "{what}");
            let got = content(&ed.state);
            assert_eq!(bits(&got[other..other + 1]), bits(&start[other..other + 1]), "{what}");
            assert!(got[ch][..ru.start].iter().chain(&got[ch][ru.end..]).all(|x| x.to_bits() == 0), "{what}");
            assert_eq!(bits(&[got[ch][ru.clone()].to_vec()]), bits(&[start[ch][ru.clone()].to_vec()]), "{what}");
            let mut m = Model(start.clone());
            m.crop(ru, ChannelMask::only(ch));
            check(&ed.state, &m, &what);
        }
    }
    // Default crossfades: the fades sit inside the silences, so the kept range is exact.
    let ed = edit::crop(&doc, 8_000..12_000, ChannelMask::only(0), Crossfades::default()).unwrap();
    assert_eq!(fade_spans(&doc, &ed.state), vec![(8_000 - 240, 240), (12_000, 240)]);
    let got = content(&ed.state);
    assert_eq!(bits(&[got[0][8_000..12_000].to_vec()]), bits(&[start[0][8_000..12_000].to_vec()]));
    assert!(got[0][..8_000 - 240].iter().chain(&got[0][12_000 + 240..]).all(|x| x.to_bits() == 0));
    assert!(std::sync::Arc::ptr_eq(&ed.state.channels()[1], &doc.channels()[1]));
}

/// One channel active (the same Result, item 4c): Paste into one channel of a stereo document
/// overwrites that channel from the cursor (or a selection's start, whatever the selection's
/// length) for the clip's length, keeps the length, leaves the other channel byte-identical,
/// and reports the pasted range (what is selected afterwards). When the clip would run past the
/// end of the file the file grows instead (#60, Audition 26.5 checked 2026-10-23): the whole
/// clip is written from the start and the other channel is padded with exact silence.
#[test]
fn one_channel_paste_overwrites_and_keeps_the_length() {
    let dir = TempDir::new("paste1");
    let s = store(&dir.0.join("s"), 1 << 20);
    let frames = 20_000usize;
    let len = frames as u64;
    let start = data(2, frames, 41);
    let doc = doc_from(&s, &start, 3_000);
    let mono = edit::copy(&doc, 1_000..2_000, ChannelMask::only(1)).unwrap();
    let mono_want = Model(start.clone()).copy(1_000..2_000, ChannelMask::only(1));
    let stereo = edit::copy(&doc, 5_000..6_500, ChannelMask::ALL).unwrap();
    let stereo_want = Model(start.clone()).copy(5_000..6_500, ChannelMask::ALL);
    let targets =
        [PasteAt::Insert(0), PasteAt::Insert(9_500), PasteAt::Insert(len - 300), PasteAt::Replace(8_000..8_010), PasteAt::Replace(3_000..12_000)];
    for ch in 0..2 {
        let other = 1 - ch;
        let mask = ChannelMask::only(ch);
        for (clip, want) in [(&mono, &mono_want), (&stereo, &stereo_want)] {
            for at in &targets {
                let r = match at {
                    PasteAt::Insert(f) => *f as usize..*f as usize,
                    PasteAt::Replace(r) => r.start as usize..r.end as usize,
                };
                let clip_len = clip.len_frames() as usize;
                let (f, t) = (r.start, r.start + clip_len);
                let what = format!("paste {at:?} channel {ch}, a {}-channel clip", clip.channel_count());
                let ed = edit::paste(&doc, at.clone(), clip, mask, NONE).unwrap();
                assert_eq!(ed.label, edit::PASTE_AUDIO);
                let src = if want.len() == 2 { &want[ch] } else { &want[0] };
                let mut m = Model(start.clone());
                m.paste(r, want, mask);
                if t > frames {
                    // #60: the clip runs past the end, so the file grows to `t` and the other
                    // channel is padded with exact silence past the old end.
                    assert_eq!(ed.change, Change::LengthFrom { frame: f as u64 }, "{what}");
                    assert_eq!(ed.state.len_frames(), t as u64, "{what}");
                    let got = content(&ed.state);
                    assert_eq!(bits(&[got[ch][..f].to_vec()]), bits(&[start[ch][..f].to_vec()]), "{what}");
                    assert_eq!(bits(&[got[ch][f..].to_vec()]), bits(&[src[..clip_len].to_vec()]), "{what}");
                    assert_eq!(bits(&[got[other][..frames].to_vec()]), bits(&[start[other].clone()]), "{what}");
                    assert!(got[other][frames..].iter().all(|x| x.to_bits() == 0), "{what}");
                } else {
                    assert_eq!(ed.change, Change::SameLength { range: f as u64..t as u64, channels: mask }, "{what}");
                    assert_eq!(ed.state.len_frames(), len, "{what}");
                    assert!(std::sync::Arc::ptr_eq(&ed.state.channels()[other], &doc.channels()[other]), "{what}");
                    let got = content(&ed.state);
                    assert_eq!(bits(&[got[ch][f..t].to_vec()]), bits(&[src[..t - f].to_vec()]), "{what}");
                    assert_eq!(
                        bits(&[got[ch][..f].to_vec(), got[ch][t..].to_vec()]),
                        bits(&[start[ch][..f].to_vec(), start[ch][t..].to_vec()]),
                        "{what}"
                    );
                }
                check(&ed.state, &m, &what);
            }
        }
        // At the very end the file grows by the clip's length (#60): the clip is written from
        // the end and the other channel is padded with silence past it.
        let ed = edit::paste(&doc, PasteAt::Insert(len), &mono, mask, NONE).unwrap();
        assert!(!ed.is_noop());
        assert_eq!(ed.label, edit::PASTE_AUDIO);
        assert_eq!(ed.change, Change::LengthFrom { frame: len });
        assert_eq!(ed.state.len_frames(), len + 1_000);
        let got = content(&ed.state);
        assert_eq!(bits(&[got[ch][len as usize..].to_vec()]), bits(&[mono_want[0].clone()]), "channel {ch}");
        assert!(got[other][len as usize..].iter().all(|x| x.to_bits() == 0), "channel {other}");
        let mut m = Model(start.clone());
        m.paste(len as usize..len as usize, &mono_want, mask);
        check(&ed.state, &m, "paste at the very end");
    }
}
