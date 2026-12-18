use soundcraft_audio_io::AudioBuffer;
use soundcraft_dsp::pan::{PanLaw, gains};
use soundcraft_model::time::Range;
use soundcraft_model::{TrackId, fader_db_to_pos};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::BitDepthSetting;

use super::model::MixerModel;
use super::strip::{SetCmd, StripState, audible, db_text, fader_pos, gain_to_db, parse_set, set, set_fader_pos, track_ids};

const RATE: u32 = 48_000;

/// The mixer over a real multitrack session of `n` mono tracks, a sine each (0.5 amplitude,
/// different pitches), with the old method names so the tests read the same.
struct Rig {
    m: MixerModel,
    mt: Multitrack,
}

fn tone(hz: f32) -> AudioBuffer {
    let frames = RATE as usize * 4;
    let t: Vec<f32> = (0..frames).map(|k| 0.5 * (std::f32::consts::TAU * hz * k as f32 / RATE as f32).sin()).collect();
    AudioBuffer { sample_rate: RATE, channels: vec![t] }
}

fn rig(n: usize) -> Rig {
    let mut mt = Multitrack::new("Mix", RATE, BitDepthSetting::Int24).unwrap();
    for i in 0..n {
        let t = mt.add_track(None, 1).unwrap();
        mt.add_clip_buffer(t, "tone", "tone.wav", tone(220.0 * 2f32.powf(i as f32 / 2.0)), 0.0).unwrap();
    }
    Rig { m: MixerModel::new(), mt }
}

impl Rig {
    fn track_ids(&self) -> Vec<TrackId> {
        track_ids(&self.mt.session)
    }
    fn set(&mut self, id: TrackId, c: SetCmd) -> Result<(), String> {
        set(&mut self.mt.session, id, c)
    }
    fn strip(&self, id: TrackId) -> Option<StripState> {
        self.m.strip(&self.mt.session, id)
    }
    fn fader_pos(&self, id: TrackId) -> f32 {
        fader_pos(&self.mt.session, id)
    }
    fn set_fader_pos(&mut self, id: TrackId, p: f32) {
        set_fader_pos(&mut self.mt.session, id, p)
    }
    fn measure(&mut self) {
        self.m.measure(&self.mt.session)
    }
    fn peak_db(&self, id: TrackId) -> f32 {
        self.m.peak_db(id)
    }
    fn audible(&self, id: TrackId) -> bool {
        audible(&self.mt.session, id)
    }
    fn control(&mut self, rest: &str) -> String {
        self.m.control(rest, Some(&mut self.mt.session))
    }
    fn render_main(&self, range: Range) -> Vec<Vec<f32>> {
        soundcraft_mix::render_range(&self.mt.session, range, 512)
    }
}

fn model() -> Rig {
    rig(3)
}

fn id(m: &Rig, n: usize) -> TrackId {
    m.track_ids()[n]
}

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
