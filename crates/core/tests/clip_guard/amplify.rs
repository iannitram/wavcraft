//! Guarded amplify tests for clip guard behaviour.

use super::*;

#[test]
fn guarded_amplify_passes_a_safe_gain_through() {
    let t = TempDir::new("safe");
    let d = data();
    let doc = doc_from(&t.0, &d);
    let (edit, applied) = amplify_guarded(&doc, 0..LEN as u64, ChannelMask::ALL, 3.0, 0.0, Crossfades::NONE).unwrap();
    assert_eq!(applied, 3.0);
    assert_eq!(edit.label, "Amplify");
    let c = content(&edit.state);
    // 10^(3/20) = 1.4125375.
    assert!(near(c[0][100_000], 0.70627, 1e-4));
    assert!(near(c[0][0], 0.35313, 1e-4));
    assert!(near(c[1][5], -0.56502, 1e-4));
    // A cut is never limited.
    let (edit, applied) = amplify_guarded(&doc, 0..LEN as u64, ChannelMask::ALL, -6.0, -20.0, Crossfades::NONE).unwrap();
    assert_eq!(applied, -6.0);
    let c = content(&edit.state);
    assert!(near(c[0][100_000], 0.25059, 1e-4));
}

#[test]
fn guarded_amplify_stops_at_the_ceiling() {
    let t = TempDir::new("clip");
    let doc = doc_from(&t.0, &data());
    let (edit, applied) = amplify_guarded(&doc, 0..LEN as u64, ChannelMask::ALL, 12.0, 0.0, Crossfades::NONE).unwrap();
    assert!(near(applied, 6.0206, 1e-3), "{applied}");
    let c = content(&edit.state);
    assert!(near(c[0][100_000], 1.0, 1e-4));
    assert!(peak_of(&c) <= 1.0 + 1e-4, "{}", peak_of(&c));
    // The right channel is scaled by the same gain (x2.0): -0.4 becomes -0.8.
    assert!(near(c[1][5], -0.8, 1e-4));
    // A ceiling of -6 dBFS lets only 0.0206 dB through: the 0.5 peak ends at 0.50119.
    let (edit, applied) = amplify_guarded(&doc, 0..LEN as u64, ChannelMask::ALL, 12.0, -6.0, Crossfades::NONE).unwrap();
    assert!(near(applied, 0.0206, 1e-3), "{applied}");
    assert!(near(content(&edit.state)[0][100_000], 0.50119, 1e-4));
}

#[test]
fn guarded_amplify_never_boosts_or_cuts_a_range_past_the_ceiling() {
    let t = TempDir::new("past");
    let d = data();
    let doc = doc_from(&t.0, &d);
    // The 0.5 peak is already above -12 dBFS: a +3 dB request becomes 0 dB, not a cut.
    let (edit, applied) = amplify_guarded(&doc, 0..LEN as u64, ChannelMask::ALL, 3.0, -12.0, Crossfades::NONE).unwrap();
    assert_eq!(applied, 0.0);
    assert_eq!(content(&edit.state), d);
}

#[test]
fn guarded_amplify_uses_the_active_channels_and_ignores_silence() {
    let t = TempDir::new("mask");
    let d = data();
    let doc = doc_from(&t.0, &d);
    // Right channel only: its 0.4 peak allows 7.9588 dB, so +12 dB is cut to that; left is untouched.
    let (edit, applied) = amplify_guarded(&doc, 0..LEN as u64, ChannelMask::only(1), 12.0, 0.0, Crossfades::NONE).unwrap();
    assert!(near(applied, 7.9588, 1e-3), "{applied}");
    let c = content(&edit.state);
    assert!(near(c[1][5], -1.0, 1e-4));
    assert_eq!(c[0], d[0]);
    // Silence has no peak to protect: the full request is applied.
    let t2 = TempDir::new("mask-silence");
    let quiet = doc_from(&t2.0, &[vec![0.0f32; 1000]]);
    let (_edit, applied) = amplify_guarded(&quiet, 0..1000, ChannelMask::ALL, 12.0, 0.0, Crossfades::NONE).unwrap();
    assert_eq!(applied, 12.0);
}

#[test]
fn guarded_amplify_measures_only_its_own_range() {
    let t = TempDir::new("range");
    let doc = doc_from(&t.0, &data());
    // Frames 0..50 000 miss the left peak: the right channel's 0.4 allows 7.9588 dB, not the 6.0206 dB of the whole file.
    let (edit, applied) = amplify_guarded(&doc, 0..50_000, ChannelMask::ALL, 12.0, 0.0, Crossfades::NONE).unwrap();
    assert!(near(applied, 7.9588, 1e-3), "{applied}");
    let c = content(&edit.state);
    assert!(near(c[1][5], -1.0, 1e-4));
    // Outside the range nothing moves.
    assert_eq!(c[0][100_000], 0.5);
}
