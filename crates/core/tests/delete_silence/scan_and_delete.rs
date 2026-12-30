//! Silence scan accuracy and Delete Silence splice tests.

use super::*;

#[test]
fn the_scan_finds_exactly_the_long_gaps_mono_and_stereo() {
    for channels in [1, 2] {
        let t = TempDir::new(&format!("scan{channels}"));
        let (data, gaps) = file(channels);
        let doc = doc_from(&store(&t.0), &data, 4_000);
        let found = scan_silence(&doc, 0..0, ChannelMask::ALL, &SilenceParams::default(), &NEVER).unwrap();
        let long: Vec<Stretch> = gaps.iter().copied().filter(|g| g.len >= 24_000).collect();
        assert_eq!(found, long, "{channels} channel(s): the 0.3 s gaps are shorter than 500 ms and stay");
        // The first gap runs across two 64 K chunk joins and is one stretch.
        assert!(found[0].start < 65_536 && found[0].start + found[0].len > 131_072);
        // A shorter minimum finds the 0.3 s gaps too.
        let all = scan_silence(&doc, 0..0, ChannelMask::ALL, &SilenceParams { min_len_ms: 250, ..SilenceParams::default() }, &NEVER).unwrap();
        assert_eq!(all, gaps);
    }
}

#[test]
fn delete_silence_removes_the_excess_and_keeps_every_tone_sample() {
    for channels in [1, 2] {
        let t = TempDir::new(&format!("del{channels}"));
        let (data, gaps) = file(channels);
        let doc = doc_from(&store(&t.0), &data, 4_000);
        // Exact splices: the whole content equals the reference.
        let d = delete_silence(&doc, 0..0, ChannelMask::ALL, &SilenceParams::default(), Crossfades::NONE, &NEVER).unwrap();
        let excess = 2 * (2 * BURST - KEEP);
        assert_eq!(d.stretches, 2);
        assert_eq!(d.removed_frames as usize, excess);
        assert_eq!(d.edit.state.len_frames() as usize, data[0].len() - excess);
        assert_eq!(d.edit.label, "Delete Silence");
        assert_eq!(content(&d.edit.state), reference(&data, &gaps), "{channels} channel(s)");
        // The source state is untouched.
        assert_eq!(content(&doc).iter().map(Vec::len).max(), Some(data[0].len()));

        // With the default crossfades the length is the same, each long gap is KEEP long, and the
        // tone bursts are bit-identical, in order.
        let d = delete_silence(&doc, 0..0, ChannelMask::ALL, &SilenceParams::default(), Crossfades::default(), &NEVER).unwrap();
        assert_eq!(d.edit.state.len_frames() as usize, data[0].len() - excess);
        let after = content(&d.edit.state);
        let r = reference(&data, &gaps);
        let mut at = 0usize;
        for b in 0..5 {
            for c in 0..channels {
                assert_eq!(after[c][at..at + BURST], r[c][at..at + BURST], "burst {b} channel {c}");
            }
            at += BURST + if b < 4 { if GAPS[b] >= 24_000 { KEEP } else { GAPS[b] } } else { 0 };
        }
        let rescan =
            scan_silence(&d.edit.state, 0..0, ChannelMask::ALL, &SilenceParams { min_len_ms: 100, ..SilenceParams::default() }, &NEVER).unwrap();
        assert_eq!(rescan.iter().map(|s| s.len as usize).collect::<Vec<_>>(), vec![KEEP, 14_400, KEEP, 14_400]);
    }
}
