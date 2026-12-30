//! Core stereo-to-mono split behavior: audio, ordering, clips, mixer, and sources.

use super::*;

#[test]
fn each_channel_goes_to_its_own_mono_track() {
    let mut m = new_session();
    let t = drums(&mut m);
    let (l, r) = m.split_to_mono(t).unwrap();
    let (lt, rt) = (track(&m, l), track(&m, r));
    assert_eq!((lt.clips().len(), rt.clips().len()), (2, 2));
    assert_eq!(audio_of(&m, &lt.clips()[0]), vec![A_LEFT.to_vec()]);
    assert_eq!(audio_of(&m, &rt.clips()[0]), vec![A_RIGHT.to_vec()]);
    assert_eq!(audio_of(&m, &lt.clips()[1]), vec![B_LEFT.to_vec()]);
    assert_eq!(audio_of(&m, &rt.clips()[1]), vec![B_RIGHT.to_vec()]);
    assert_eq!(m.session.pool.get(source_of(&lt.clips()[0])).unwrap().buffer.sample_rate, RATE);
    assert_eq!((lt.format, rt.format), (ChannelFormat::Mono, ChannelFormat::Mono));
    assert_eq!((lt.kind, rt.kind), (TrackKind::Audio, TrackKind::Audio));
}

#[test]
fn the_pair_takes_the_place_of_the_stereo_track_and_is_named_from_it() {
    let mut m = new_session();
    let intro = m.add_track_format(Some("Intro"), ChannelFormat::Mono).unwrap();
    m.add_clip_buffer(intro, "Hello", "hello.wav", AudioBuffer { sample_rate: RATE, channels: vec![vec![0.5, -0.5]] }, 0.5).unwrap();
    let t = drums(&mut m);
    let outro = m.add_track_format(Some("Outro"), ChannelFormat::Stereo).unwrap();
    m.add_clip_buffer(outro, "Bye", "bye.wav", stereo(&B_LEFT, &B_RIGHT), 2.0).unwrap();
    let (intro_before, outro_before) = (track(&m, intro).clone(), track(&m, outro).clone());

    let (l, r) = m.split_to_mono(t).unwrap();

    assert_eq!(names(&m), ["Intro", "Drums L", "Drums R", "Outro"]);
    assert_eq!((m.session.tracks[1].id, m.session.tracks[2].id), (l, r));
    assert!(l != r && l != t && r != t);
    assert!(m.session.track(t).is_none());
    assert_eq!(track(&m, intro), &intro_before);
    assert_eq!(track(&m, outro), &outro_before);
    assert_eq!(m.track_count(), 4);
}

#[test]
fn clips_keep_their_timing_and_settings() {
    let mut m = new_session();
    let t = drums(&mut m);
    {
        let tr = m.session.track_mut(t).unwrap();
        let pl = tr.playlist_mut().unwrap();
        pl.clips[0].gain_db = -3.0;
        pl.clips[0].color = Some([1, 2, 3]);
        pl.clips[0].rating = 4;
        pl.clips[1].length = 1;
        let src = source_of(&pl.clips[1]);
        pl.clips[1].content = ClipContent::Audio { source: src, offset: 1 };
    }
    let before: Vec<Clip> = track(&m, t).clips().to_vec();
    let (l, r) = m.split_to_mono(t).unwrap();
    for id in [l, r] {
        let clips = track(&m, id).clips();
        assert_eq!(clips.len(), 2);
        for (new, old) in clips.iter().zip(&before) {
            assert_eq!(new.name, old.name);
            assert_eq!((new.start, new.length), (old.start, old.length));
            assert_eq!((new.gain_db, new.color, new.rating), (old.gain_db, old.color, old.rating));
            assert_eq!(offset_of(new), offset_of(old));
            assert!(new.id != old.id);
        }
        assert_eq!((clips[0].start, clips[0].length), (0, 4));
        assert_eq!((clips[1].start, clips[1].length), (48_000, 1));
        assert_eq!(offset_of(&clips[1]), 1);
        assert_eq!((clips[0].gain_db, clips[0].color, clips[0].rating), (-3.0, Some([1, 2, 3]), 4));
    }
    let ids: Vec<_> = [l, r].iter().flat_map(|i| track(&m, *i).clips().iter().map(|c| c.id)).collect();
    assert!((0..ids.len()).all(|i| (i + 1..ids.len()).all(|j| ids[i] != ids[j])));
    assert_eq!(m.clip_count(), 4);
}

#[test]
fn the_mixer_settings_are_copied_except_pan_and_record_arm() {
    let mut m = new_session();
    let t = drums(&mut m);
    {
        let tr = m.session.track_mut(t).unwrap();
        tr.mixer.volume_db = -6.0;
        tr.mixer.trim_db = 2.5;
        tr.mixer.mute = true;
        tr.mixer.solo = true;
        tr.mixer.record_arm = true;
        tr.mixer.input_monitor = true;
        tr.color = [10, 20, 30];
        tr.comments = "take 3".to_string();
    }
    let (l, r) = m.split_to_mono(t).unwrap();
    for id in [l, r] {
        let tr = track(&m, id);
        assert_eq!((tr.mixer.volume_db, tr.mixer.trim_db), (-6.0, 2.5));
        assert_eq!((tr.mixer.mute, tr.mixer.solo), (true, true));
        assert_eq!((tr.mixer.record_arm, tr.mixer.input_monitor), (false, false));
        assert_eq!(tr.color, [10, 20, 30]);
        assert_eq!(tr.comments, "take 3");
    }
    assert_eq!(track(&m, l).mixer.pan, vec![-1.0]);
    assert_eq!(track(&m, r).mixer.pan, vec![1.0]);
}

#[test]
fn each_source_becomes_two_mono_sources_and_the_old_one_goes() {
    let mut m = new_session();
    let t = drums(&mut m);
    let old: Vec<SourceId> = track(&m, t).clips().iter().map(source_of).collect();
    assert_eq!((m.session.sources.len(), m.session.pool.len()), (2, 2));
    let (l, r) = m.split_to_mono(t).unwrap();
    assert_eq!((m.session.sources.len(), m.session.pool.len()), (4, 4));
    for o in &old {
        assert!(m.session.source(*o).is_none());
        assert!(!m.session.pool.contains(*o));
    }
    let kick_l = m.session.source(source_of(&track(&m, l).clips()[0])).unwrap();
    let kick_r = m.session.source(source_of(&track(&m, r).clips()[0])).unwrap();
    assert_eq!((kick_l.name.as_str(), kick_l.path.as_str()), ("Kick L", "Kick L.wav"));
    assert_eq!((kick_r.name.as_str(), kick_r.path.as_str()), ("Kick R", "Kick R.wav"));
    assert!(kick_l.id != kick_r.id);
    for s in [kick_l, kick_r] {
        assert_eq!((s.channels, s.frames, s.sample_rate), (1, 4, RATE));
        assert!(s.unsaved);
        assert_eq!(s.format, soundcraft_audio_io::FileFormat::Wav);
        assert!(m.session.pool.contains(s.id));
    }
    let snare_l = m.session.source(source_of(&track(&m, l).clips()[1])).unwrap();
    assert_eq!((snare_l.name.as_str(), snare_l.frames), ("Snare L", 2));
    assert!(m.session.clips_using(snare_l.id).next().is_some());
}
