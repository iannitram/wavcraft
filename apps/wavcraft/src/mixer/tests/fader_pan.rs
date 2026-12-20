//! Fader taper, pan law, and meter-response tests for the mixer.

use super::*;

#[test]
fn the_fader_taper_round_trips_through_the_model() {
    let mut m = model();
    let t = id(&m, 0);
    for db in [-96.0, -60.0, -24.0, -12.0, -6.0, 0.0, 3.0, 12.0] {
        m.set(t, SetCmd { vol: Some(db), ..SetCmd::default() }).unwrap();
        let pos = m.fader_pos(t);
        assert!((0.0..=1.0).contains(&pos), "{db} dB gave position {pos}");
        m.set_fader_pos(t, pos);
        let back = m.strip(t).unwrap().volume_db;
        assert!((back - db).abs() < 0.05, "{db} dB -> position {pos} -> {back} dB");
    }
    // Positions go through the model's volume and come back, and rise with the fader.
    let mut last = f32::MIN;
    for i in 0..=100 {
        let pos = i as f32 / 100.0;
        m.set_fader_pos(t, pos);
        let db = m.strip(t).unwrap().volume_db;
        assert!(db >= last, "the taper must not fall: {last} then {db} at {pos}");
        last = db;
        if db > -100.0 {
            assert!((m.fader_pos(t) - pos).abs() < 0.001, "position {pos} -> {db} dB -> {}", m.fader_pos(t));
        }
    }
    // Unity sits at a fixed place, the top at +12 dB, the bottom at -inf.
    m.set_fader_pos(t, 1.0);
    assert_eq!(m.strip(t).unwrap().volume_db, 12.0);
    m.set_fader_pos(t, 0.0);
    assert_eq!(db_text(m.strip(t).unwrap().volume_db), "-inf");
}

#[test]
fn the_model_clamps_a_fader_and_a_pan_out_of_range() {
    let mut m = model();
    let t = id(&m, 1);
    m.set(t, SetCmd { vol: Some(40.0), pan: Some(3.0), ..SetCmd::default() }).unwrap();
    let s = m.strip(t).unwrap();
    assert_eq!((s.volume_db, s.pan), (12.0, 1.0));
}

#[test]
fn the_pan_law_is_the_dsp_laws_and_the_engine_follows_it() {
    // The law itself: centre -3 dB, hard sides full, constant power across the sweep.
    let (l, r) = gains(0.0, PanLaw::Minus3);
    assert!((gain_to_db(l) + 3.01).abs() < 0.05 && (l - r).abs() < 1e-6);
    assert_eq!(gains(-1.0, PanLaw::Minus3), (1.0, 0.0));
    for i in -10..=10 {
        let (l, r) = gains(i as f32 / 10.0, PanLaw::Minus3);
        assert!((l * l + r * r - 1.0).abs() < 0.01, "pan {i}: {l} {r}");
    }
    // Through the model: pan a track hard left and the left channel carries the tone alone.
    let mut m = model();
    let t = id(&m, 0);
    for (pan, want_l, want_r) in [(-1.0, true, false), (1.0, false, true), (0.0, true, true)] {
        m.set(t, SetCmd { pan: Some(pan), ..SetCmd::default() }).unwrap();
        for other in [id(&m, 1), id(&m, 2)] {
            m.set(other, SetCmd { mute: Some(true), ..SetCmd::default() }).unwrap();
        }
        let out = m.render_main(Range::new(9_600, 12_000));
        let peak = |c: &Vec<f32>| c.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert_eq!(peak(&out[0]) > 0.1, want_l, "pan {pan}: left {}", peak(&out[0]));
        assert_eq!(peak(&out[1]) > 0.1, want_r, "pan {pan}: right {}", peak(&out[1]));
    }
    // Centre: the tone (0.5) is 3 dB down on each side.
    m.set(t, SetCmd { pan: Some(0.0), ..SetCmd::default() }).unwrap();
    let out = m.render_main(Range::new(9_600, 12_000));
    let peak = out[0].iter().fold(0.0f32, |a, b| a.max(b.abs()));
    assert!((gain_to_db(peak) - (gain_to_db(0.5) - 3.01)).abs() < 0.3, "centre peak {} dB", gain_to_db(peak));
}

#[test]
fn the_meter_follows_the_fader_and_the_pan() {
    let mut m = model();
    let t = id(&m, 0);
    m.set(t, SetCmd { vol: Some(0.0), pan: Some(-1.0), ..SetCmd::default() }).unwrap();
    m.measure();
    let full = m.peak_db(t);
    assert!((full - gain_to_db(0.5)).abs() < 0.5, "unity, hard left: {full} dB");
    m.set(t, SetCmd { vol: Some(-12.0), ..SetCmd::default() }).unwrap();
    m.measure();
    let down = m.peak_db(t);
    assert!((full - down - 12.0).abs() < 0.5, "12 dB down: {full} -> {down}");
}
