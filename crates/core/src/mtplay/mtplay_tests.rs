use std::sync::Arc;
use std::time::{Duration, Instant};

use soundcraft_audio_io::AudioBuffer;
use soundcraft_mix::{MixEngine, mark_audio_thread};
use soundcraft_model::{AutomationMode, BitDepthSetting};

use super::{PlaybackSession, SilentPlayer, render};
use crate::multitrack::Multitrack;
use crate::multitrack::clip_ops::needs_render_prep;

fn tone(rate: u32, secs: f32, freq: f32, amp: f32) -> AudioBuffer {
    let n = (rate as f32 * secs) as usize;
    let ch: Vec<f32> = (0..n).map(|i| (i as f32 / rate as f32 * freq * std::f32::consts::TAU).sin() * amp).collect();
    AudioBuffer { sample_rate: rate, channels: vec![ch.clone(), ch] }
}

fn two_tone_session() -> Multitrack {
    let mut mt = Multitrack::new("T", 48_000, BitDepthSetting::Float32).unwrap();
    let a = mt.add_track(None, 2).unwrap();
    let b = mt.add_track(None, 2).unwrap();
    mt.add_clip_buffer(a, "a", "a.wav", tone(48_000, 1.0, 440.0, 0.25), 0.0).unwrap();
    mt.add_clip_buffer(b, "b", "b.wav", tone(48_000, 1.0, 1000.0, 0.125), 0.0).unwrap();
    mt
}

#[test]
fn two_tracks_render_to_the_sum_of_their_tones() {
    let mt = two_tone_session();
    let out = render(&mt, 1000, 4000);
    assert!(out.len() >= 2 && out[0].len() == 4000);
    let (ta, tb) = (tone(48_000, 1.0, 440.0, 0.25), tone(48_000, 1.0, 1000.0, 0.125));
    for (ch, plane) in out.iter().enumerate().take(2) {
        for (i, got) in plane.iter().enumerate() {
            let want = ta.channels[ch][1000 + i] + tb.channels[ch][1000 + i];
            assert!((got - want).abs() < 1e-4, "ch {ch} frame {i}: {got} vs {want}");
        }
    }
}

#[test]
fn a_muted_track_drops_out_of_the_sum() {
    let mut mt = two_tone_session();
    let id = mt.find_track("1").unwrap();
    mt.set_mute(id, true).unwrap();
    let out = render(&mt, 0, 2000);
    let tb = tone(48_000, 1.0, 1000.0, 0.125);
    assert!((0..2000).all(|i| (out[0][i] - tb.channels[0][i]).abs() < 1e-4));
}

fn wait_for_prefetch(ps: &PlaybackSession, frames: u64) {
    crate::mtrecord::wait_until("read-ahead rings to fill", Duration::from_secs(20), || {
        ps.readers.iter().all(|(id, (_, ra))| {
            let chs = ps.session.pool.get_source(*id).map_or(0, |s| s.channels());
            (0..chs).all(|ch| ra.prefetched_until(ch) >= frames)
        })
    });
}

#[test]
fn the_playback_session_plays_the_same_samples_through_read_ahead() {
    let mt = two_tone_session();
    let ps = PlaybackSession::new(&mt);
    wait_for_prefetch(&ps, 2048 + 2);
    let mut engine = MixEngine::new(48_000.0, 512);
    let mut out = vec![vec![0.0; 512]; 2];
    let mut got = Vec::new();
    mark_audio_thread();
    for blk in 0..4 {
        engine.render(&ps.session, blk * 512, 512, &mut out);
        got.extend_from_slice(&out[0]);
    }
    let want = render(&mt, 0, 2048);
    assert!(got.iter().zip(&want[0]).all(|(a, b)| (a - b).abs() < 1e-4));
    assert_eq!(ps.underruns(), 0);
}

#[test]
fn a_muted_master_silences_the_playback_snapshot() {
    let mut mt = two_tone_session();
    mt.set_master_volume_db(-6.0).unwrap();
    mt.set_master_mute(true).unwrap();
    let ps = PlaybackSession::new(&mt);
    let master = ps.session.master().unwrap();
    assert_eq!(master.mixer.volume_db, -144.0);
    assert_eq!(master.mixer.automation_mode, AutomationMode::Off);
    wait_for_prefetch(&ps, 512);
    let mut engine = MixEngine::new(48_000.0, 512);
    let mut out = vec![vec![1.0; 512]; 2];
    mark_audio_thread();
    engine.render(&ps.session, 0, 512, &mut out);
    assert!(out.iter().flatten().all(|&sample| sample == 0.0));
    assert_eq!(ps.underruns(), 0);
    let original = mt.session.master().unwrap();
    assert_eq!(original.mixer.volume_db, -6.0);
    assert_eq!(original.mixer.automation_mode, AutomationMode::Read);
    mt.set_master_mute(false).unwrap();
    assert!(render(&mt, 0, 512).iter().flatten().any(|&sample| sample != 0.0));
}

#[test]
fn the_silent_player_advances_in_real_time_and_stops() {
    let mt = two_tone_session();
    let ps = Arc::new(PlaybackSession::new(&mt));
    wait_for_prefetch(&ps, 24_000);
    let p = SilentPlayer::new(ps);
    let t0 = Instant::now();
    p.play(0);
    crate::mtrecord::wait_until("SilentPlayer to advance at least 0.3 s", Duration::from_secs(20), || p.position() >= 14_400);
    let at = p.position();
    let elapsed = t0.elapsed().as_secs_f64();
    assert!(p.is_playing());
    let secs = at as f64 / 48_000.0;
    assert!(secs >= 0.3 && secs <= elapsed + 0.05, "position {at} ({secs:.3} s) in {elapsed:.3} s");
    p.stop();
    std::thread::sleep(Duration::from_millis(50));
    let held = p.position();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(p.position(), held);
}

#[test]
fn render_skips_prep_for_disjoint_sessions_and_resolves_overlaps_when_present() {
    let mut mt = two_tone_session();
    assert!(!needs_render_prep(&mt.session), "plain non-overlapping session borrows directly");
    let a = mt.find_track("1").unwrap();
    // Add a second clip on track 1 overlapping [0.25s, 0.75s) with higher z-order.
    let dc = AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5; 24_000], vec![0.5; 24_000]] };
    mt.add_clip_buffer(a, "top", "top.wav", dc, 0.25).unwrap();
    assert!(needs_render_prep(&mt.session), "overlapping clips trigger render prep");
    let out = render(&mt, 12_000, 1024);
    let tb = tone(48_000, 1.0, 1000.0, 0.125);
    // On track 1 the top clip (0.5 DC) occludes track 1's 440 Hz tone; track 2 still sums in.
    for (i, &got) in out[0].iter().enumerate().take(1024) {
        let want = 0.5 + tb.channels[0][12_000 + i];
        assert!((got - want).abs() < 1e-4, "frame {i}: got {got}, want {want}");
    }
}
