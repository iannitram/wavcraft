//! DeClipper scan and repair accuracy tests.

use super::*;

#[test]
fn scan_finds_every_clipped_run_in_both_channels_including_across_a_chunk_join() {
    let f = fixture();
    let tmp = TempDir::new("scan");
    let e = editor(&tmp.0, &f.clipped);
    let doc = e.history.current();
    let got = declip::scan(doc, 0..0, ChannelMask::ALL, &Params::default(), &AtomicBool::new(false)).unwrap();
    assert!(!got.truncated);
    for (ch, clipped) in f.clipped.iter().enumerate().take(2) {
        let want = runs(clipped, 3);
        let have: Vec<(u64, u64)> = got.regions.iter().filter(|r| r.channel == ch).map(|r| (r.start, r.len)).collect();
        assert_eq!(have, want, "channel {ch}");
        assert!(!want.is_empty());
    }
    // At least one run really straddles a 64 K join.
    let join = BLOCK_FRAMES as u64;
    assert!(
        got.regions.iter().any(|r| r.start < join && r.end() > join) || got.regions.iter().any(|r| r.start < 2 * join && r.end() > 2 * join),
        "a run must straddle a chunk join"
    );
    assert!(got.regions.iter().all(|r| r.peak >= 0.98));
}

#[test]
fn repair_cuts_the_error_by_70_percent_leaves_the_rest_bit_identical_and_is_one_undo() {
    let f = fixture();
    let tmp = TempDir::new("repair");
    let mut e = editor(&tmp.0, &f.clipped);
    let doc = e.history.current().clone();
    let cancel = AtomicBool::new(false);
    let scan = declip::scan(&doc, 0..0, ChannelMask::ALL, &Params::default(), &cancel).unwrap();
    let r = declip::declip(&doc, 0..0, ChannelMask::ALL, &Params::default(), Crossfades::NONE, &cancel).unwrap();
    assert_eq!(r.found, scan.regions.len());
    // The right channel starts inside a run at frame 0: no good samples before it to fit.
    assert_eq!((r.repaired, r.skipped), (scan.regions.len() - 1, 1));
    assert_eq!(r.edit.label, "DeClipper");
    e.history.push_edit(r.edit);
    assert_eq!(e.history.undo_label(), Some("DeClipper"));
    let after = now(&e);

    let (mut err_before, mut err_after) = (0.0f64, 0.0f64);
    #[allow(clippy::needless_range_loop)]
    for ch in 0..2 {
        let mut inside = vec![false; after[ch].len()];
        for r in scan.regions.iter().filter(|r| r.channel == ch) {
            for i in r.start..r.end() {
                inside[i as usize] = true;
                let d0 = f64::from(f.clipped[ch][i as usize]) - f64::from(f.original[ch][i as usize]);
                let d1 = f64::from(after[ch][i as usize]) - f64::from(f.original[ch][i as usize]);
                err_before += d0 * d0;
                err_after += d1 * d1;
            }
        }
        for (i, inn) in inside.iter().enumerate() {
            if !inn {
                assert_eq!(after[ch][i].to_bits(), f.clipped[ch][i].to_bits(), "ch {ch} frame {i} must be untouched");
            }
        }
    }
    let (rms_before, rms_after) = (err_before.sqrt(), err_after.sqrt());
    assert!(rms_after <= 0.3 * rms_before, "error fell from {rms_before} to {rms_after}");

    // Repaired peaks may exceed the old clip level.
    assert!(after.iter().flatten().any(|x| x.abs() > 1.0));

    e.history.undo();
    assert_eq!(now(&e), f.clipped, "one undo restores the clipped file exactly");
}
