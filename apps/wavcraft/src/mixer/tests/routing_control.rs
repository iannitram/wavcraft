//! Mute, solo, control-line parsing, and session-sync tests for the mixer.

use super::*;

#[test]
fn mute_silences_a_strip_and_the_meter() {
    let mut m = model();
    let (a, b) = (id(&m, 0), id(&m, 1));
    m.measure();
    assert!(m.audible(a) && m.peak_db(a) > -20.0);
    m.set(a, SetCmd { mute: Some(true), ..SetCmd::default() }).unwrap();
    m.measure();
    assert!(!m.audible(a));
    assert!(m.peak_db(a) < -100.0, "muted strip still reads {} dB", m.peak_db(a));
    assert!(m.audible(b) && m.peak_db(b) > -20.0, "the others play on");
    m.set(a, SetCmd { mute: Some(false), ..SetCmd::default() }).unwrap();
    assert!(m.audible(a));
}

#[test]
fn solo_silences_the_others_and_several_solos_stack() {
    let mut m = model();
    let (a, b, c) = (id(&m, 0), id(&m, 1), id(&m, 2));
    m.set(b, SetCmd { solo: Some(true), ..SetCmd::default() }).unwrap();
    assert_eq!((m.audible(a), m.audible(b), m.audible(c)), (false, true, false));
    m.measure();
    assert!(m.peak_db(a) < -100.0 && m.peak_db(c) < -100.0 && m.peak_db(b) > -20.0);
    m.set(c, SetCmd { solo: Some(true), ..SetCmd::default() }).unwrap();
    assert_eq!((m.audible(a), m.audible(b), m.audible(c)), (false, true, true));
    // Mute beats solo: a soloed, muted strip is silent.
    m.set(b, SetCmd { mute: Some(true), ..SetCmd::default() }).unwrap();
    assert!(!m.audible(b));
    // Clearing every solo brings the rest back.
    for t in [b, c] {
        m.set(t, SetCmd { solo: Some(false), mute: Some(false), ..SetCmd::default() }).unwrap();
    }
    assert!(m.audible(a) && m.audible(b) && m.audible(c));
    // The rule agrees with what the engine renders: only the soloed track is in the mix.
    m.set(a, SetCmd { solo: Some(true), ..SetCmd::default() }).unwrap();
    m.set(a, SetCmd { pan: Some(-1.0), ..SetCmd::default() }).unwrap();
    let out = m.render_main(Range::new(9_600, 12_000));
    let rms = |c: &Vec<f32>| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt();
    assert!((rms(&out[0]) - 0.5 / 2f32.sqrt()).abs() < 0.02, "only track 1 should sound: {}", rms(&out[0]));
}

#[test]
fn control_lines_parse_and_apply() {
    assert_eq!(
        parse_set(&["vol=-6", "pan=0.5", "mute=1", "solo=0"]).unwrap(),
        SetCmd { vol: Some(-6.0), pan: Some(0.5), mute: Some(true), solo: Some(false) }
    );
    assert!(parse_set(&[]).is_err());
    assert!(parse_set(&["mute=2"]).is_err());
    assert!(parse_set(&["vol=loud"]).is_err());
    assert!(parse_set(&["vol=NaN"]).is_err());
    assert!(parse_set(&["colour=red"]).is_err());
    let mut m = model();
    let ok = m.control("set 2 vol=-6 pan=-0.5 mute=1");
    assert!(ok.starts_with("OK tracks=3"), "{ok}");
    let t2 = ok.split(" | ").find(|p| p.starts_with("t2 ")).unwrap();
    assert!(t2.contains("vol=-6.00") && t2.contains("pan=-0.50") && t2.contains("mute=1") && t2.contains("audible=0"), "{t2}");
    assert!(m.control("set 9 vol=0").starts_with("ERR"));
    assert!(m.control("set master vol=-3").starts_with("OK"));
    assert!(m.control("nonsense").starts_with("ERR"));
    assert!(m.control("state").contains("| master vol=-3.00"));
}

#[test]
fn strips_follow_the_session() {
    let mut r = rig(2);
    assert_eq!(r.track_ids().len(), 2);
    assert!(r.control("state").starts_with("OK tracks=2"));
    assert!(r.control("state").contains("| master "), "the session has a master strip");
    // A track added to the session is a new strip; one removed is gone.
    let t3 = r.mt.add_track(Some("Vox"), 2).unwrap();
    assert!(r.control("state").starts_with("OK tracks=3"));
    assert_eq!(r.m.strip(&r.mt.session, t3).unwrap().name, "Vox");
    let first = id(&r, 0);
    r.mt.remove_track(first).unwrap();
    let line = r.control("state");
    assert!(line.starts_with("OK tracks=2"), "{line}");
    assert!(r.control("set 3 vol=0").starts_with("ERR"), "the removed strip's number is gone");
    assert_eq!(r.strip(first), None);
    // Strips are in session order, and the master strip is not a track.
    assert_eq!(r.m.strip(&r.mt.session, id(&r, 0)).unwrap().name, "Audio 2");
}

#[test]
fn a_fader_change_is_in_the_session_state() {
    let mut r = rig(2);
    let t2 = id(&r, 1);
    r.set_fader_pos(t2, fader_db_to_pos(-6.0));
    r.control("set 2 pan=0.5 mute=1");
    let state: serde_json::Value = serde_json::from_str(&r.mt.state_json()).unwrap();
    let t = &state["tracks"][1];
    assert!((t["volume_db"].as_f64().unwrap() + 6.0).abs() < 0.05, "{t}");
    assert_eq!((t["mute"].as_bool(), t["pan"].as_f64()), (Some(true), Some(0.5)));
    // And the other way: the session's own edit shows on the strip.
    r.mt.set_volume_db(t2, -20.0).unwrap();
    assert_eq!(r.strip(t2).unwrap().volume_db, -20.0);
    // Without a session the verb says so.
    assert!(MixerModel::new().control("state", None).starts_with("ERR MIXER: no multitrack session"));
}

#[test]
fn solo_safe_stays_audible_unless_muted() {
    let mut m = model();
    let (a, b) = (id(&m, 0), id(&m, 1));
    assert!(m.set(b, SetCmd { solo: Some(true), ..SetCmd::default() }).is_ok());
    assert!(!m.audible(a), "unsoloed track is silenced while another is soloed");
    let mut found = false;
    if let Some(track) = m.mt.session.track_mut(a) {
        track.mixer.solo_safe = true;
        found = true;
    }
    assert!(found, "track a must exist");
    assert!(m.audible(a), "solo-safe track stays audible while another is soloed");
    assert!(m.set(a, SetCmd { mute: Some(true), ..SetCmd::default() }).is_ok());
    assert!(!m.audible(a), "mute overrides solo-safe");
    assert!(m.set(a, SetCmd { solo: Some(true), ..SetCmd::default() }).is_ok());
    assert!(!m.audible(a), "mute overrides solo and solo-safe together");
    assert!(m.set(a, SetCmd { mute: Some(false), ..SetCmd::default() }).is_ok());
    assert!(m.audible(a), "unmuted solo + solo-safe track is audible");
}
