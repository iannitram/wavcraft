//! Paste channel-mapping rules, foreign-store block import, and sample-rate/channel guards.

use wavcraft_core::doc::edit::{self, Change, ChannelMask, EditError, PasteAt};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};

use super::{Model, NONE, RATE, TempDir, check, content, data, doc_from, store};

/// Test 9: paste channel rules.
#[test]
fn paste_maps_channels_as_specified() {
    let dir = TempDir::new("t9");
    let s = store(&dir.0.join("s"), 1 << 20);
    let st = data(2, 10_000, 9);
    let stereo = doc_from(&s, &st, 3_000);
    let mo = data(1, 8_000, 10);
    let mono = doc_from(&s, &mo, 3_000);
    // mono -> stereo: both channels get it.
    let clip = edit::copy(&mono, 100..600, ChannelMask::ALL).unwrap();
    let out = edit::paste(&stereo, PasteAt::Insert(5_000), &clip, ChannelMask::ALL, NONE).unwrap();
    let mut m = Model(st.clone());
    m.paste(5_000..5_000, &[mo[0][100..600].to_vec()], ChannelMask::ALL);
    check(&out.state, &m, "mono into stereo");
    assert_eq!(out.change, Change::LengthFrom { frame: 5_000 });
    // stereo -> mono: mixed (the mean), as new blocks.
    let clip = edit::copy(&stereo, 2_000..2_500, ChannelMask::ALL).unwrap();
    let out = edit::paste(&mono, PasteAt::Replace(10..510), &clip, ChannelMask::ALL, NONE).unwrap();
    let mix: Vec<f32> = (2_000..2_500).map(|i| (st[0][i] + st[1][i]) * 0.5).collect();
    let mut m = Model(mo.clone());
    m.paste(10..510, &[mix], ChannelMask::ALL);
    check(&out.state, &m, "stereo into mono");
    assert_eq!(out.change, Change::SameLength { range: 10..510, channels: ChannelMask::only(0) });
    // stereo -> stereo: channel to channel.
    let out = edit::paste(&stereo, PasteAt::Insert(0), &clip, ChannelMask::ALL, NONE).unwrap();
    let mut m = Model(st.clone());
    m.paste(0..0, &Model(st.clone()).copy(2_000..2_500, ChannelMask::ALL), ChannelMask::ALL);
    check(&out.state, &m, "stereo into stereo");
    // A one-channel clip (right only) into stereo goes to both.
    let right = edit::copy(&stereo, 0..100, ChannelMask::only(1)).unwrap();
    let out = edit::paste(&stereo, PasteAt::Insert(0), &right, ChannelMask::ALL, NONE).unwrap();
    assert_eq!(content(&out.state)[0][..100], st[1][..100]);
    // A clip from another document's store is copied in.
    let dir2 = TempDir::new("t9-other");
    let s2 = store(&dir2.0.join("s"), 1 << 20);
    let other = doc_from(&s2, &data(2, 1_000, 11), 1_000);
    let foreign = edit::copy(&other, 0..1_000, ChannelMask::ALL).unwrap();
    let out = edit::paste(&stereo, PasteAt::Insert(0), &foreign, ChannelMask::ALL, NONE).unwrap();
    assert!(out.state.channels().iter().all(|c| c.pieces().iter().all(|p| p.block().belongs_to(&s))));
    let mut m = Model(st.clone());
    m.paste(0..0, &data(2, 1_000, 11), ChannelMask::ALL);
    check(&out.state, &m, "clip from another store");
    // Other sample rates and channel layouts are refused.
    let other_rate =
        DocState::new(s.clone(), vec![Channel::from_pieces([Piece::zeros(100).unwrap()])], 44_100, SourceFormat::synthetic(44_100, 1)).unwrap();
    let c44 = edit::copy(&other_rate, 0..100, ChannelMask::ALL).unwrap();
    assert!(matches!(
        edit::paste(&stereo, PasteAt::Insert(0), &c44, ChannelMask::ALL, NONE),
        Err(EditError::SampleRate { clip: 44_100, doc: 48_000 })
    ));
    let three = DocState::new(
        s.clone(),
        (0..3).map(|_| Channel::from_pieces([Piece::zeros(100).unwrap()])).collect(),
        RATE,
        SourceFormat::synthetic(RATE, 3),
    )
    .unwrap();
    let c3 = edit::copy(&three, 0..100, ChannelMask::ALL).unwrap();
    assert!(matches!(edit::paste(&stereo, PasteAt::Insert(0), &c3, ChannelMask::ALL, NONE), Err(EditError::Channels { clip: 3, doc: 2 })));
}
