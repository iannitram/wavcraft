use wavcraft_core::mtrecord::Recorder;

use super::super::state::MtView;
use super::tokens;

#[test]
fn quotes_keep_spaces_in_one_word() {
    assert_eq!(tokens(r#"add "Lead Vox" /tmp/a b.wav 1.5"#).unwrap(), ["add", "Lead Vox", "/tmp/a", "b.wav", "1.5"]);
    assert_eq!(tokens(r#"add "Lead Vox" "/tmp/a b.wav" 1.5"#).unwrap().len(), 4);
    assert!(tokens(r#"add "open"#).is_err());
    assert_eq!(tokens("").unwrap().len(), 0);
}

#[test]
fn the_control_verbs_set_the_master() {
    let mut v = MtView::default();
    assert!(v.control("MASTER", "vol=-3", None).starts_with("ERR no session"));
    assert!(v.control("SESSION", "new X master=quad", None).starts_with("ERR"));
    assert_eq!(v.control("SESSION", "new X master=5.1", None), "OK");
    assert_eq!(v.control("TRACK", "add Surr 5.1", None), "OK tracks=1");
    assert_eq!(v.control("MASTER", "vol=-6 mute=1", None), "OK");
    let st = v.control("SESSION", "state", None);
    assert!(st.contains(r#""master":{"channels":6"#) && st.contains(r#""mute":true"#) && st.contains(r#""volume_db":-6.0"#), "{st}");
    assert!(v.control("MASTER", "vol=x", None).starts_with("ERR"));
    assert_eq!(v.control("SESSION", "new Y", None), "OK");
    assert_eq!(v.control("TRACK", "add Surr 5.1", None), "OK tracks=1", "a 5.1 track is allowed beside a stereo master too (#333)");
}

#[test]
fn cliptype_assigns_one_or_many_and_sets_the_filter() {
    let mut v = MtView::default();
    assert!(v.control("CLIPTYPE", "1 1 music", None).starts_with("ERR no session"));
    v.control("SESSION", "new T", None);
    v.control("TRACK", "add A", None);
    assert!(v.control("CLIPTYPE", "A 1 music", None).starts_with("ERR no clip 1"));
    assert!(v.control("CLIPTYPE", "A all music", None).starts_with("ERR no clips"));
    assert!(v.control("CLIPTYPE", "A 1", None).starts_with("ERR usage"));
    assert!(v.control("CLIPTYPE", "filter foley", None).starts_with("ERR no audio type"));
    assert_eq!(v.control("CLIPTYPE", "filter sfx", None), "OK filter=sfx");
    assert!(v.control("SESSION", "state", None).contains(r#""filter":"sfx""#));
    assert_eq!(v.control("CLIPTYPE", "filter all", None), "OK filter=all");
}

#[test]
fn the_control_verbs_make_a_session_with_tracks() {
    let mut v = MtView::default();
    assert!(v.control("TRACK", "add", None).starts_with("ERR no session"));
    assert_eq!(v.control("SESSION", "new Demo rate=44100 depth=16", None), "OK");
    assert!(v.show, "making a session shows it");
    assert_eq!(v.control("TRACK", "add Drums", None), "OK tracks=1");
    assert_eq!(v.control("TRACK", "add", None), "OK tracks=2");
    assert_eq!(v.control("TRACK", "add Sur fmt=5.1", None), "OK tracks=3");
    assert!(v.control("TRACK", "add Bad fmt=7.1", None).starts_with("ERR"));
    assert_eq!(v.control("TRACK", "format Sur mono", None), "OK");
    assert_eq!(v.control("TRACK", "remove Sur", None), "OK tracks=2");
    assert_eq!(v.control("TRACK", r#"rename 2 "Lead Vox""#, None), "OK");
    assert!(v.control("TRACK", "rename 2 drums", None).starts_with("ERR"));
    assert_eq!(v.control("TRACK", "remove drums", None), "OK tracks=1");
    assert!(v.control("SESSION", "state", None).contains(r#""name":"Lead Vox""#));
    assert!(v.control("SESSION", "new X rate=3", None).starts_with("ERR"));
    assert_eq!(v.control("VIEW", "waveform", None), "OK view=waveform");
    assert!(v.control("CLIP", "add 1 /nonexistent/x.wav 0", None).starts_with("ERR cannot read"));
}

#[test]
fn smarker_verbs_add_rename_navigate_and_delete() {
    let mut v = MtView::default();
    assert!(v.control("SMARKER", "add 1", None).starts_with("ERR no session"));
    v.control("SESSION", "new Demo", None);
    assert_eq!(v.control("SMARKER", "add 4", None), "OK index=1 markers=1");
    assert_eq!(v.control("SMARKER", "add 1 2.5", None), "OK index=1 markers=2");
    assert_eq!(v.control("SMARKER", "rename 2 \"Last one\"", None), "OK");
    assert!(v.control("SMARKER", "state", None).contains(r#""name":"Last one""#));
    assert_eq!(v.control("SMARKER", "next", None), "OK index=1 playhead=1");
    assert_eq!(v.control("SMARKER", "next", None), "OK index=2 playhead=4");
    assert!(v.control("SMARKER", "next", None).starts_with("ERR"));
    assert_eq!(v.control("SMARKER", "prev", None), "OK index=1 playhead=1");
    assert_eq!(v.control("SMARKER", "delete 1", None), "OK markers=1");
    assert!(v.control("SMARKER", "delete 5", None).starts_with("ERR"));
    assert!(v.control("SMARKER", "add x", None).starts_with("ERR"));
    assert!(v.control("SMARKER", "bogus", None).starts_with("ERR usage"));
}

#[test]
fn save_and_open_by_control_keep_the_state() {
    let dir = std::env::temp_dir().join(format!("wavcraft-ui-sf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("s.wcsession");
    let mut v = MtView::default();
    assert!(v.control("SESSION", &format!("save {}", file.display()), None).starts_with("ERR no session"));
    v.control("SESSION", "new Demo", None);
    v.control("TRACK", "add Drums", None);
    let before = v.control("SESSION", "state", None);
    assert!(v.control("SESSION", &format!("save {}", file.display()), None).starts_with("OK exported=0"));
    let mut w = MtView::default();
    assert_eq!(w.control("SESSION", &format!("open {}", file.display()), None), "OK offline=0");
    assert_eq!(w.control("SESSION", "state", None), before);
    assert!(w.control("SESSION", &format!("open {}", dir.join("nope").display()), None).starts_with("ERR"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_session_is_refused_while_recording() {
    let tmp = std::env::temp_dir().join(format!("wavcraft-mtui-{}", std::process::id()));
    let mut v = MtView::default();
    assert_eq!(v.control("SESSION", "new A", None), "OK");
    assert_eq!(v.control("TRACK", "add Vox", None), "OK tracks=1");
    let plans = {
        let mt = v.mt.as_mut().unwrap();
        let id = mt.session.tracks[0].id;
        mt.arm_track(id, Some(1)).unwrap();
        mt.plan_takes(&tmp, 8)
    };
    v.recorder = Some(Recorder::start_fake(plans, 48_000, 0).unwrap());
    let answer = v.control("SESSION", "new B", None);
    assert!(answer.starts_with("ERR") && answer.contains("stop it first"), "{answer}");
    assert!(v.control("SESSION", "state", None).contains(r#""name":"A""#), "the session is still the first one");
    assert!(v.recorder.is_some(), "and the recording goes on");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn clipprop_needs_a_session_and_a_clip_and_checks_its_values() {
    let mut v = MtView::default();
    assert!(v.control("CLIPPROP", "1 0 tempo=90", None).starts_with("ERR no session"));
    v.control("SESSION", "new Demo", None);
    v.control("TRACK", "add Drums", None);
    assert!(v.control("CLIPPROP", "1 0 tempo=90", None).starts_with("ERR the track has 0 clip"));
    assert!(v.control("CLIPPROP", "1", None).starts_with("ERR usage"));
    assert!(v.control("CLIPPROP", "1 x", None).starts_with("ERR <i>"));
    assert!(v.control("CLIPPROP", "nope 0", None).starts_with("ERR no track"));
}

#[test]
fn the_auto_verbs_add_move_delete_and_thin_points() {
    let mut v = MtView::default();
    assert!(v.control("AUTO", "state", None).starts_with("ERR no session"));
    v.control("SESSION", "new Demo", None);
    v.control("TRACK", "add Drums", None);
    assert_eq!(v.control("AUTO", "add Drums volume 1 0", None), "OK index=0 points=1");
    assert_eq!(v.control("AUTO", "add 1 vol 2 -3", None), "OK index=1 points=2");
    assert_eq!(v.control("AUTO", "add 1 volume 3 -6", None), "OK index=2 points=3");
    assert_eq!(v.control("AUTO", "move Drums volume 0 4 -9", None), "OK index=2 points=3");
    assert_eq!(v.control("AUTO", "thin Drums volume 0.5", None), "OK removed=1 points=2");
    assert_eq!(v.control("AUTO", "delete Drums volume 0", None), "OK points=1");
    assert!(v.control("AUTO", "delete Drums volume 5", None).starts_with("ERR no point 5"));
    assert!(v.control("AUTO", "add Drums mute 1 1", None).starts_with("ERR automation lanes here"));
    assert!(v.control("AUTO", "add Drums pan x 1", None).starts_with("ERR"));
    assert_eq!(v.control("AUTO", "show Drums pan", None), "OK");
    let st = v.control("AUTO", "state", None);
    assert!(st.contains(r#""shown":{"Drums":"pan"}"#) && st.contains(r#""volume":[[4.0,-9.0]]"#), "{st}");
}
