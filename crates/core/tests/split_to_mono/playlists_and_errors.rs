//! Playlist sharing, empty tracks, refusal cases, and long name truncation tests.

use super::*;

#[test]
fn clips_that_shared_a_source_still_share_and_every_playlist_is_split() {
    let mut m = new_session();
    let t = drums(&mut m);
    {
        let tr = m.session.track_mut(t).unwrap();
        let mut again = tr.clips()[0].clone();
        again.start = 96_000;
        tr.playlist_mut().unwrap().clips.push(again);
        let mut take = Playlist::new("Take 2");
        take.clips.push(tr.clips()[1].clone());
        tr.playlists.push(take);
    }
    let fresh = m.session.new_clip_id();
    let fresh2 = m.session.new_clip_id();
    {
        let tr = m.session.track_mut(t).unwrap();
        tr.playlists[0].clips[2].id = fresh;
        tr.playlists[1].clips[0].id = fresh2;
    }
    let (l, r) = m.split_to_mono(t).unwrap();
    assert_eq!((m.session.sources.len(), m.session.pool.len()), (4, 4));
    for (id, kick, snare) in [(l, A_LEFT.to_vec(), B_LEFT.to_vec()), (r, A_RIGHT.to_vec(), B_RIGHT.to_vec())] {
        let tr = track(&m, id);
        assert_eq!(tr.playlists.len(), 2);
        assert_eq!(tr.playlists[0].name, "Drums");
        assert_eq!(tr.playlists[1].name, "Take 2");
        let c = tr.playlists[0].clips.clone();
        assert_eq!(c.len(), 3);
        assert_eq!(source_of(&c[0]), source_of(&c[2]));
        assert_eq!(audio_of(&m, &c[2]), vec![kick]);
        assert_eq!(c[2].start, 96_000);
        assert_eq!(tr.playlists[1].clips.len(), 1);
        assert_eq!(audio_of(&m, &tr.playlists[1].clips[0]), vec![snare]);
        assert_eq!(source_of(&tr.playlists[1].clips[0]), source_of(&c[1]));
    }
}

#[test]
fn an_empty_stereo_track_splits_into_two_empty_mono_tracks() {
    let mut m = new_session();
    let t = m.add_track_format(Some("Bed"), ChannelFormat::Stereo).unwrap();
    let (l, r) = m.split_to_mono(t).unwrap();
    assert_eq!(names(&m), ["Bed L", "Bed R"]);
    assert_eq!((track(&m, l).clips().len(), track(&m, r).clips().len()), (0, 0));
    assert_eq!((m.session.sources.len(), m.session.pool.len()), (0, 0));
}

#[test]
fn an_unknown_track_a_mono_track_and_a_master_are_refused_and_nothing_changes() {
    let mut m = new_session();
    let _ = drums(&mut m);
    let voice = m.add_track_format(Some("Voice"), ChannelFormat::Mono).unwrap();
    let master = m.session.master().expect("a new session has its master").id;
    let before = snapshot(&m);
    let tracks_before = m.session.tracks.clone();

    let e = m.split_to_mono(TrackId(987_654)).unwrap_err();
    assert!(e.0.contains("no such track"), "{e}");
    let e = m.split_to_mono(voice).unwrap_err();
    assert!(e.0.contains("only a stereo track can be split") && e.0.contains("Voice"), "{e}");
    let e = m.split_to_mono(master).unwrap_err();
    assert!(e.0.contains("is not an audio track"), "{e}");

    assert_eq!(snapshot(&m), before);
    assert_eq!(m.session.tracks, tracks_before);
}

#[test]
fn a_name_another_track_already_has_is_refused_for_either_side_in_any_case() {
    for taken in ["Drums L", "drums r"] {
        let mut m = new_session();
        let t = drums(&mut m);
        m.add_track_format(Some(taken), ChannelFormat::Mono).unwrap();
        let before = snapshot(&m);
        let e = m.split_to_mono(t).unwrap_err();
        assert!(e.0.contains("already a track named"), "{taken}: {e}");
        assert_eq!(snapshot(&m), before, "{taken}");
    }
}

#[test]
fn clip_audio_that_is_missing_or_not_two_channels_is_refused_and_nothing_changes() {
    for mono_instead in [false, true] {
        let mut m = new_session();
        let t = drums(&mut m);
        let second = source_of(&track(&m, t).clips()[1]);
        m.session.pool.remove(second);
        if mono_instead {
            let one = AudioBuffer { sample_rate: RATE, channels: vec![vec![0.5, 0.5]] };
            m.session.pool.insert(second, std::sync::Arc::new(soundcraft_model::SourceAudio::new(one)));
        }
        let before = snapshot(&m);
        let tracks_before = m.session.tracks.clone();
        let e = m.split_to_mono(t).unwrap_err();
        assert!(e.0.contains("two channels"), "{mono_instead}: {e}");
        assert_eq!(snapshot(&m), before);
        assert_eq!(m.session.tracks, tracks_before);
    }
}

#[test]
fn a_long_name_is_cut_to_fit_and_counted_in_characters() {
    // Exactly at the limit: 254 characters plus " L" is 256. One more character is cut.
    let at = "a".repeat(MAX_NAME_CHARS - 2);
    let over = "a".repeat(MAX_NAME_CHARS - 1);
    assert_eq!(split_name(&at, 'L'), format!("{at} L"));
    assert_eq!(split_name(&over, 'L'), format!("{at} L"));
    assert_eq!(split_name(&"a".repeat(MAX_NAME_CHARS), 'R'), format!("{at} R"));
    assert_eq!(split_name("Drums", 'R'), "Drums R");
    assert_eq!(split_name(&at, 'L').chars().count(), MAX_NAME_CHARS);
    let wide = "\u{e9}".repeat(MAX_NAME_CHARS);
    let cut = split_name(&wide, 'L');
    assert_eq!(cut.chars().count(), MAX_NAME_CHARS);
    assert!(cut.ends_with("\u{e9} L"));

    let mut m = new_session();
    let t = m.add_track_format(Some(&over), ChannelFormat::Stereo).unwrap();
    m.split_to_mono(t).unwrap();
    assert_eq!(names(&m), [format!("{at} L"), format!("{at} R")]);
}
