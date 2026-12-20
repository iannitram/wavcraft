//! Effects rack mailbox parking, reset consumption, processing, and integer output tests.

use super::*;

#[test]
fn reopening_parks_the_stored_rack_for_each_new_device_rate() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 8]] });
    let shared = shared_with(&state);
    let active = rack_of(&[("invert", None)]);

    for rate in [44_100, 96_000] {
        shared.rack_new.store(false, Ordering::Release);
        park_rack(&shared, &active, 2, rate).unwrap();
        assert!(shared.rack_new.load(Ordering::Acquire));
        let slot = shared.rack_mailbox.lock().unwrap();
        let rack = slot.as_ref().expect("active rack is parked");
        assert_eq!(rack.channels(), 2);
        assert_eq!(rack.rate(), rate);
    }

    let inactive = RackConfig::new();
    park_rack(&shared, &inactive, 2, 96_000).unwrap();
    assert!(shared.rack_new.load(Ordering::Acquire));
    assert!(shared.rack_mailbox.lock().unwrap().is_none());
}

#[test]
fn a_rejected_rack_is_not_stored_for_the_next_reopen() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 8]] });
    let (commands, _inbox) = channel();
    let mut player = Player {
        shared: Arc::new(shared_with(&state)),
        commands,
        stream: None,
        sink: None,
        error: None,
        device: String::new(),
        host: String::new(),
        buffer: None,
        buffer_range: None,
        wanted: OutputChoice::default(),
        out_channels: 2,
        out_rate: 48_000,
        rack_config: Mutex::new(None),
        held: Mutex::new(None),
        wraps_base: AtomicU32::new(0),
        reopens: AtomicU32::new(0),
        metronome: Mutex::new(Metronome::default()),
    };
    let good = rack_of(&[("invert", None)]);
    player.set_rack(&good).unwrap();
    assert_eq!(*player.rack_config.lock().unwrap(), Some(good.clone()));

    // A device with no channels: the rack is refused, so the stored settings stay the last
    // good ones instead of the refused one.
    player.out_channels = 0;
    let refused = rack_of(&[("invert", None), ("invert", None)]);
    assert_ne!(refused, good);
    assert!(player.set_rack(&refused).is_err());
    assert_eq!(*player.rack_config.lock().unwrap(), Some(good.clone()), "the refused settings are not stored");

    // With no good settings yet, a refused rack stores nothing at all.
    player.rack_config = Mutex::new(None);
    assert!(player.set_rack(&refused).is_err());
    assert!(player.rack_config.lock().unwrap().is_none());
}

#[test]
fn a_start_sets_the_rack_reset_flag_and_the_callback_consumes_it_once() {
    let shared = Shared::new();
    assert!(!shared.rack_reset.load(Ordering::Acquire));
    shared.start(0.0, 1000.0);
    assert!(shared.rack_reset.load(Ordering::Acquire), "start asks for a rack reset");
    let mut rack = None;
    assert!(take_rack_reset(&shared, &mut rack));
    assert!(!shared.rack_reset.load(Ordering::Acquire), "the callback consumed the flag");
    assert!(!take_rack_reset(&shared, &mut rack), "it is consumed only once");
    // A seek or restart goes through start_with too.
    shared.start_with(500.0, 1000.0, || {});
    assert!(shared.rack_reset.load(Ordering::Acquire));
    assert!(take_rack_reset(&shared, &mut rack));
    assert!(!take_rack_reset(&shared, &mut rack));
}

#[test]
fn a_rack_parked_in_the_mailbox_processes_what_plays() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5; 5000], vec![-0.25; 5000]] });
    let shared = shared_with(&state);
    let mut local = None;
    // Nothing parked: the callback keeps no rack.
    take_rack(&shared, &mut local);
    assert!(local.is_none());
    // Park Invert + Gain -6.0206 dB (two slots), as Player::set_rack does.
    let cfg = rack_of(&[("invert", None), ("gain", Some(vec![-6.0206]))]);
    *shared.rack_mailbox.lock().unwrap() = Some(Box::new(RackProcessor::new(&cfg, 2, 48_000).unwrap()));
    shared.rack_new.store(true, Ordering::Release);
    // A busy mailbox is skipped, not waited for.
    {
        let _held = shared.rack_mailbox.lock().unwrap();
        take_rack(&shared, &mut local);
        assert!(local.is_none() && shared.rack_new.load(Ordering::Acquire));
    }
    take_rack(&shared, &mut local);
    assert!(local.is_some() && !shared.rack_new.load(Ordering::Acquire));
    // 3000 frames: more than one rack chunk.
    play(&shared, &state, 0.0, 5000.0);
    let mut out = vec![0.0f32; 6000];
    render(&shared, &mut out, 2, 48_000.0);
    run_rack(local.as_mut().unwrap(), &mut out, 2);
    for f in [0usize, 1, 1023, 1024, 2999] {
        assert!((out[2 * f] + 0.25).abs() < 1e-4 && (out[2 * f + 1] - 0.125).abs() < 1e-4, "frame {f}: {} {}", out[2 * f], out[2 * f + 1]);
    }
    // Swapping in "no rack" leaves the old one in the mailbox for the UI to drop.
    shared.rack_new.store(true, Ordering::Release);
    take_rack(&shared, &mut local);
    assert!(local.is_none() && shared.rack_mailbox.lock().unwrap().is_some());
}

#[test]
fn the_rack_runs_on_integer_output_and_leaves_extra_channels_alone() {
    let cfg = rack_of(&[("invert", None)]);
    let mut rack = RackProcessor::new(&cfg, 2, 48_000).unwrap();
    let mut out = vec![0i16; 4 * 3];
    for f in 0..3 {
        out[4 * f] = 8192;
        out[4 * f + 1] = -16384;
        out[4 * f + 2] = 1234;
    }
    run_rack(&mut rack, &mut out, 4);
    for f in 0..3 {
        assert!((i32::from(out[4 * f]) + 8192).abs() <= 1 && (i32::from(out[4 * f + 1]) - 16384).abs() <= 1, "{out:?}");
        assert_eq!((out[4 * f + 2], out[4 * f + 3]), (1234, 0), "channels 3 and 4 are not the rack's");
    }
}
