use crate::effects;

use super::*;

fn rack_with(slots: &[(&str, &str)]) -> RackConfig {
    let mut c = RackConfig::new();
    for (i, (id, args)) in slots.iter().enumerate() {
        let e = effects::find(id).unwrap();
        c.set_slot(i, id, Some(effects::parse_params(e, args).unwrap())).unwrap();
    }
    c
}

fn run(config: &RackConfig, input: &[f32]) -> Vec<f32> {
    let mut p = RackProcessor::new(config, 1, 48_000).unwrap();
    let mut buf = input.to_vec();
    p.process_block(&mut [&mut buf[..]]);
    buf
}

#[test]
fn an_empty_rack_passes_audio_through() {
    let x: Vec<f32> = (0..3000).map(|i| (i as f32 * 0.01).sin()).collect();
    assert_eq!(run(&RackConfig::new(), &x), x);
}

#[test]
fn slots_run_in_order_and_bypass_costs_nothing() {
    let x = vec![0.5f32; 2500];
    let c = rack_with(&[("invert", ""), ("gain", "gain_db=-6.0206")]);
    let y = run(&c, &x);
    assert!(y.iter().all(|v| (v + 0.25).abs() < 1e-4), "{:?}", &y[..3]);
    let mut off = c.clone();
    off.set_slot_power(0, false).unwrap();
    let y = run(&off, &x);
    assert!(y.iter().all(|v| (v - 0.25).abs() < 1e-4));
    off.set_slot_power(1, false).unwrap();
    assert_eq!(run(&off, &x), x);
    assert!(!off.is_active());
    let mut master = c;
    master.power = false;
    assert_eq!(run(&master, &x), x, "master power off bypasses everything");
}

#[test]
fn powered_off_slots_open_no_stream() {
    let x: Vec<f32> = (0..3000).map(|i| (i as f32 * 0.01).sin() * 0.5).collect();
    let mut c = rack_with(&[("invert", ""), ("gain", "gain_db=-6")]);
    assert_eq!(RackProcessor::new(&c, 1, 48_000).unwrap().streams.len(), 2);

    c.set_slot_power(1, false).unwrap();
    let mut p = RackProcessor::new(&c, 1, 48_000).unwrap();
    assert_eq!(p.streams.len(), 1, "the powered-off gain slot opens no stream");
    let mut buf = x.clone();
    p.process_block(&mut [&mut buf[..]]);
    assert!(buf.iter().all(|v| v.is_finite()));
    assert_eq!(buf, x.iter().map(|v| -v).collect::<Vec<f32>>(), "invert only, bit for bit");

    c.set_slot_power(0, false).unwrap();
    let mut p = RackProcessor::new(&c, 1, 48_000).unwrap();
    assert_eq!(p.streams.len(), 0, "both slots off: no stream");
    let mut buf = x.clone();
    p.process_block(&mut [&mut buf[..]]);
    assert!(buf.iter().all(|v| v.is_finite()));
    assert_eq!(buf, x, "both slots off: bit for bit bypass");

    let mut m = rack_with(&[("invert", "")]);
    m.power = false;
    let p = RackProcessor::new(&m, 1, 48_000).unwrap();
    assert_eq!(p.streams.len(), 0, "master power off: no stream");
    assert_eq!(run(&m, &x), x, "master power off: bit for bit bypass");
}

#[test]
fn gains_and_mix() {
    let x = vec![0.5f32; 100];
    let mut c = rack_with(&[("invert", "")]);
    c.set_input_db(-6.0206).unwrap();
    c.set_output_db(6.0206).unwrap();
    assert!(run(&c, &x).iter().all(|v| (v + 0.5).abs() < 1e-3));
    c.set_input_db(0.0).unwrap();
    c.set_output_db(0.0).unwrap();
    c.set_mix(50.0).unwrap();
    assert!(run(&c, &x).iter().all(|v| v.abs() < 1e-6), "half of +0.5 and half of -0.5");
    c.set_mix(0.0).unwrap();
    assert_eq!(run(&c, &x), x);
    assert!(c.set_mix(101.0).is_err() && c.set_input_db(99.0).is_err() && c.set_slot(99, "gain", None).is_err());
    assert!(c.set_slot(0, "nonesuch", None).is_err() && c.set_slot(0, "gain", Some(vec![500.0])).is_err());
}

#[test]
fn block_size_does_not_change_the_result() {
    let x: Vec<f32> = (0..5000).map(|i| (i as f32 * 0.02).sin() * 0.5).collect();
    let c = rack_with(&[("gain", "gain_db=-3"), ("invert", "")]);
    let whole = run(&c, &x);
    let mut p = RackProcessor::new(&c, 1, 48_000).unwrap();
    let mut piecewise = x.clone();
    for part in piecewise.chunks_mut(137) {
        p.process_block(&mut [part]);
    }
    assert_eq!(whole, piecewise);
}

#[test]
fn bypass_keeps_the_slots_but_turns_everything_off() {
    let mut c = rack_with(&[("invert", "")]);
    c.bypass();
    assert!(!c.power && !c.slots[0].enabled && c.slots[0].effect.as_deref() == Some("invert"));
    assert!(!c.is_active());
}

#[test]
fn describe_lists_the_slots() {
    let c = rack_with(&[("gain", "gain_db=-6")]);
    let d = c.describe();
    assert!(d.contains("1:gain:on gain_db=-6") && d.contains("2:-") && d.starts_with("power=on in=0 out=0 mix=100"), "{d}");
}
