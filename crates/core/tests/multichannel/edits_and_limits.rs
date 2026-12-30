//! Selective multichannel edit tests and channel-count refusal limits.

use super::*;

#[test]
fn an_edit_on_three_of_thirty_two_channels_leaves_the_others_identical() {
    let t = TempDir::new("edit");
    let d = data(32, 2 * BLOCK_FRAMES + 10);
    let doc = doc_from(&t.0.join("store"), &d, None);
    let mask = ChannelMask::only(2).with(17).with(30);
    let range = (BLOCK_FRAMES as u64 - 500)..(BLOCK_FRAMES as u64 + 700);
    let edited = edit::silence(&doc, range.clone(), mask, Crossfades::NONE).unwrap();
    assert!(!edited.is_noop());
    let path = t.0.join("edited.wav");
    save_wav(&edited.state, &path, SampleType::Int16, &mut |_| {}).unwrap();
    let back = content(&reopen(&path, &t.0.join("sessions")));
    for (c, (got, want)) in back.iter().zip(&d).enumerate() {
        if [2, 17, 30].contains(&c) {
            assert!(got[range.start as usize..range.end as usize].iter().all(|v| *v == 0.0), "channel {c} silenced");
            assert_eq!(got[..range.start as usize], want[..range.start as usize], "channel {c} before");
            assert_eq!(got[range.end as usize..], want[range.end as usize..], "channel {c} after");
        } else {
            assert_eq!(got, want, "channel {c} untouched");
        }
    }
    // A delete on some channels keeps the length and the other channels too.
    let del = edit::delete(&doc, 100..400, mask, Crossfades::NONE).unwrap();
    assert_eq!(del.state.len_frames(), doc.len_frames());
    assert_eq!(del.state.source().channel_mask, None);
}

#[test]
fn more_than_thirty_two_channels_are_refused_by_name() {
    let t = TempDir::new("many");
    let doc = doc_from(&t.0.join("store"), &data(33, 10), None);
    let path = t.0.join("many.wav");
    save_wav(&doc, &path, SampleType::Int16, &mut |_| {}).unwrap();
    let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
    match open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)) {
        Err(OpenError::Decode(m)) => assert!(m.contains("33 channels") && m.contains("32"), "{m}"),
        other => unreachable!("expected a refusal, got {:?}", other.map(|d| d.channel_count())),
    }
}

#[test]
fn all_channels_edits_reach_past_channel_sixty_four() {
    let t = TempDir::new("sixty-five");
    let d = data(65, 300);
    let doc = doc_from(&t.0.join("store"), &d, None);
    let range = 50u64..120;
    let deleted = edit::delete(&doc, range.clone(), ChannelMask::ALL, Crossfades::NONE).unwrap();
    assert_eq!(deleted.state.len_frames(), 230, "Delete shortens the document");
    assert_eq!(deleted.label, edit::DELETE, "every channel means Delete, not Delete Audio");
    for (c, (channel, want)) in content(&deleted.state).iter().zip(&d).enumerate() {
        let want: Vec<f32> = want[..50].iter().chain(&want[120..]).copied().collect();
        assert_eq!(channel, &want, "channel {c} lost the range, not its audio");
    }
    let clip = edit::copy(&doc, range, ChannelMask::ALL).unwrap();
    assert_eq!(clip.channel_count(), 65, "Copy takes every channel");
    let want: Vec<Vec<f32>> = d.iter().map(|c| c[50..120].to_vec()).collect();
    assert_eq!(clip_content(&clip), want, "every channel copied");
}

/// A hand-built AIFF (big-endian, 16-bit, 48 kHz) of `channels` channels and one frame.
fn aiff_with_channels(channels: i16) -> Vec<u8> {
    let data_len = usize::from(channels.unsigned_abs()) * 2;
    let mut comm = Vec::new();
    comm.extend_from_slice(&channels.to_be_bytes());
    comm.extend_from_slice(&1u32.to_be_bytes());
    comm.extend_from_slice(&16u16.to_be_bytes());
    // 48 000 Hz as an 80-bit extended float: exponent 15 (biased 16398), explicit-integer mantissa.
    comm.extend_from_slice(&0x400Eu16.to_be_bytes());
    comm.extend_from_slice(&(48_000u64 << 48).to_be_bytes());
    let mut ssnd = Vec::new();
    ssnd.extend_from_slice(&0u32.to_be_bytes());
    ssnd.extend_from_slice(&0u32.to_be_bytes());
    ssnd.resize(8 + data_len, 0);
    let mut body = b"AIFF".to_vec();
    body.extend_from_slice(b"COMM");
    body.extend_from_slice(&18u32.to_be_bytes());
    body.extend_from_slice(&comm);
    body.extend_from_slice(b"SSND");
    body.extend_from_slice(&(ssnd.len() as u32).to_be_bytes());
    body.extend_from_slice(&ssnd);
    let mut file = b"FORM".to_vec();
    file.extend_from_slice(&(body.len() as u32).to_be_bytes());
    file.extend_from_slice(&body);
    file
}

#[test]
fn an_aiff_with_too_many_channels_is_refused_by_name() {
    for n in [33i16, 5000] {
        let t = TempDir::new(&format!("aiff-{n}"));
        let path = t.0.join("many.aiff");
        std::fs::write(&path, aiff_with_channels(n)).unwrap();
        let sessions = t.0.join("sessions");
        let opts = OpenOptions { sessions_root: Some(sessions.clone()), ..OpenOptions::default() };
        match open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)) {
            Err(OpenError::Decode(m)) => assert!(m.contains(&format!("{n} channels")) && m.contains("32"), "{m}"),
            other => unreachable!("expected a refusal, got {:?}", other.map(|d| d.channel_count())),
        }
        let left = std::fs::read_dir(&sessions).map_or(0, |d| d.count());
        assert_eq!(left, 0, "no session folder is left after a refusal of {n} channels");
    }
}
