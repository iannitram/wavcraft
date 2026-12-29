//! Registration and frequency-response tests for the core filter and EQ effects.

use super::{BLOCK_FRAMES, TempDir, by_name, channel, editor, effects, gain_at, near, run, sine};

#[test]
fn the_five_are_registered_with_settings() {
    for id in ["parametric_eq", "high_pass", "low_pass", "notch", "dc_offset"] {
        assert!(effects::find(id).is_some(), "{id}");
        assert!(by_name(&format!("effect.{id}")).is_some(), "effect.{id} in the action table");
    }
    assert_eq!(effects::find("parametric_eq").unwrap().parameters().len(), effects::peq::COUNT);
    assert_eq!(effects::find("high_pass").unwrap().parameters().len(), 2);
    assert_eq!(effects::find("notch").unwrap().parameters().len(), 22);
    assert!(effects::find("dc_offset").unwrap().parameters().is_empty());
    // the slope is a choice written as the number
    let p = effects::parse_params(effects::find("high_pass").unwrap(), "cutoff=120Hz slope=24").unwrap();
    assert_eq!(p, vec![120.0, 1.0]);
}

#[test]
fn parametric_eq_bells_and_shelves_hit_their_gain() {
    near(gain_at("parametric_eq", "mid1_freq=1000 mid1_gain_db=6 mid1_q=1", 1000.0), 6.0, 0.15, "bell +6 at its centre");
    near(gain_at("parametric_eq", "mid1_freq=1000 mid1_gain_db=6 mid1_q=1", 60.0), 0.0, 0.3, "bell far below");
    near(gain_at("parametric_eq", "mid2_freq=2000 mid2_gain_db=-9 mid2_q=2", 2000.0), -9.0, 0.15, "bell -9 at its centre");
    near(gain_at("parametric_eq", "low_freq=200 low_gain_db=6", 40.0), 6.0, 0.3, "low shelf +6 well below");
    near(gain_at("parametric_eq", "low_freq=200 low_gain_db=6", 5000.0), 0.0, 0.3, "low shelf well above");
    near(gain_at("parametric_eq", "high_freq=4000 high_gain_db=-6", 16000.0), -6.0, 0.4, "high shelf -6 well above");
    near(gain_at("parametric_eq", "high_freq=4000 high_gain_db=-6", 200.0), 0.0, 0.3, "high shelf well below");
    near(gain_at("parametric_eq", "", 1000.0), 0.0, 1e-3, "all bands flat");
}

#[test]
fn high_pass_and_low_pass_cut_at_the_slope() {
    near(gain_at("high_pass", "cutoff=1000 slope=12", 1000.0), -3.01, 0.15, "high-pass 12 at cutoff");
    near(gain_at("high_pass", "cutoff=1000 slope=12", 250.0), -24.1, 1.0, "high-pass 12: two octaves down");
    near(gain_at("high_pass", "cutoff=1000 slope=24", 250.0), -48.2, 2.0, "high-pass 24: two octaves down");
    near(gain_at("high_pass", "cutoff=1000 slope=24", 1000.0), -3.01, 0.15, "high-pass 24 at cutoff");
    near(gain_at("high_pass", "cutoff=100 slope=24", 8000.0), 0.0, 0.1, "high-pass passes the highs");
    near(gain_at("low_pass", "cutoff=1000 slope=12", 1000.0), -3.01, 0.15, "low-pass 12 at cutoff");
    near(gain_at("low_pass", "cutoff=1000 slope=12", 4000.0), -24.1, 1.5, "low-pass 12: two octaves up");
    near(gain_at("low_pass", "cutoff=1000 slope=24", 4000.0), -48.2, 3.0, "low-pass 24: two octaves up");
    near(gain_at("low_pass", "cutoff=8000 slope=24", 200.0), 0.0, 0.1, "low-pass passes the lows");
}

#[test]
fn notch_cuts_its_centre_by_the_depth_and_leaves_the_rest() {
    const ONE: &str = "on2=off on3=off on4=off on5=off on6=off";
    near(gain_at("notch", &format!("freq1=1000 gain1=-40 {ONE}"), 1000.0), -40.0, 0.5, "notch depth at its centre");
    near(gain_at("notch", &format!("freq1=1000 gain1=-20 {ONE}"), 1000.0), -20.0, 0.3, "notch depth 20");
    near(gain_at("notch", &format!("freq1=1000 gain1=-40 {ONE}"), 100.0), 0.0, 0.1, "notch far below");
    near(gain_at("notch", &format!("freq1=1000 gain1=-40 {ONE}"), 10000.0), 0.0, 0.1, "notch far above");
    // Narrow is wider than Super Narrow: more cut a sixth of an octave away
    let wide = gain_at("notch", &format!("freq1=1000 gain1=-40 width=0 {ONE}"), 1120.0);
    let narrow = gain_at("notch", &format!("freq1=1000 gain1=-40 width=2 {ONE}"), 1120.0);
    assert!(wide < narrow - 3.0, "Narrow {wide:.2} dB should cut more than Super Narrow {narrow:.2} dB at 1.12 kHz");
    // Fix Gain to gives every enabled notch that gain, and a positive one boosts.
    near(gain_at("notch", &format!("freq1=1000 gain1=-40 fix_gain=on fix_gain_db=12 {ONE}"), 1000.0), 12.0, 0.3, "fixed boost");
    // A notch that is off does nothing.
    near(gain_at("notch", "on1=off on2=off on3=off on4=off on5=off on6=off", 60.0), 0.0, 0.01, "all off");
}

#[test]
fn dc_offset_is_removed_and_the_signal_kept() {
    let tmp = TempDir::new("dc");
    let n = 3 * BLOCK_FRAMES + 1234; // crosses several chunks
    let tone = sine(440.0, n);
    let input: Vec<f32> = tone.iter().map(|v| v + 0.3).collect();
    let right: Vec<f32> = tone.iter().map(|v| v - 0.1).collect();
    let mut e = editor(&tmp.0, &[input.clone(), right]);
    run(&mut e, "dc_offset", "", 0..0); // the whole file
    for c in 0..2 {
        let out = channel(&e, c);
        let mean = out.iter().map(|&v| f64::from(v)).sum::<f64>() / n as f64;
        assert!(mean.abs() < 1e-4, "channel {c} mean after: {mean}");
        let want = tone.clone();
        let worst = out.iter().zip(&want).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(worst < 2e-3, "channel {c}: the tone is kept (worst difference {worst})");
    }
    assert_eq!(e.history.undo_label(), Some("Remove DC Offset"));
}
