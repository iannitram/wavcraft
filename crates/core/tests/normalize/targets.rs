//! Registration, default, dB, percent, and equal-channel Normalize tests.

use super::*;

#[test]
fn normalize_is_registered_with_audition_defaults() {
    let n = effects::find("normalize").expect("normalize is in the registry");
    assert_eq!(n.name(), "Normalize");
    assert!(by_name("effect.normalize").is_some(), "effect.normalize in the action table");
    let ids: Vec<_> = n.parameters().iter().map(|p| p.id).collect();
    assert_eq!(ids, ["percent", "db", "unit", "equally", "dc_bias"]);
    assert_eq!(Params::defaults(n), vec![100.0, 0.0, 0.0, 1.0, 0.0]);
    assert_eq!(effects::parse_params(n, "percent=50").unwrap(), vec![50.0, 0.0, 0.0, 1.0, 0.0]);
    assert_eq!(effects::parse_params(n, "db=-3dB unit=dB").unwrap(), vec![100.0, -3.0, 1.0, 1.0, 0.0]);
    assert_eq!(effects::parse_params(n, "equally=off dc_bias=on").unwrap(), vec![100.0, 0.0, 0.0, 0.0, 1.0]);
    assert!(effects::parse_params(n, "percent=150").is_err());
    assert!(effects::parse_params(n, "db=1").is_err());
}

#[test]
fn normalize_default_brings_the_whole_file_to_100_percent() {
    let tmp = TempDir::new("default");
    let n = 3 * BLOCK_FRAMES + 500; // crosses chunk joins
    let input = tone_with_spike(0.4, n, BLOCK_FRAMES + 10, -0.5);
    let mut e = editor(&tmp.0, std::slice::from_ref(&input));
    run(&mut e, "", 0..0); // the whole file, default settings
    let out = channel(&e, 0);
    assert_eq!(out[BLOCK_FRAMES + 10], -1.0, "the negative spike is the peak and lands on full scale");
    assert!(db(peak(&out)).abs() <= 0.01, "peak {} dBFS, want 0", db(peak(&out)));
    assert_eq!(out, scaled(&input, 2.0), "every sample times 2");
    assert_eq!(e.history.undo_label(), Some("Normalize"));
}

#[test]
fn normalize_to_a_db_target() {
    let tmp = TempDir::new("db");
    let n = 2 * BLOCK_FRAMES + 77;
    let input = tone_with_spike(0.4, n, 1000, 0.5);
    let mut e = editor(&tmp.0, std::slice::from_ref(&input));
    run(&mut e, "unit=dB db=-6", 0..0);
    let got = db(peak(&channel(&e, 0)));
    assert!((got + 6.0).abs() <= 0.01, "peak {got} dBFS, want -6");
}

#[test]
fn normalize_to_a_percent_target() {
    let tmp = TempDir::new("percent");
    let n = 2 * BLOCK_FRAMES + 77;
    let input = tone_with_spike(0.4, n, 1000, 0.5);
    let mut e = editor(&tmp.0, std::slice::from_ref(&input));
    run(&mut e, "percent=25", 0..0);
    let out = channel(&e, 0);
    assert!((db(peak(&out)) - db(0.25)).abs() <= 0.01, "peak {}, want 0.25", peak(&out));
    assert_eq!(out, scaled(&input, 0.5), "every sample times 0.5");
}

#[test]
fn normalize_all_channels_equally_keeps_the_balance() {
    let tmp = TempDir::new("equally");
    let n = 2 * BLOCK_FRAMES + 5;
    let l = tone_with_spike(0.4, n, 300, 0.5);
    let r = tone_with_spike(0.2, n, 90_000, 0.25);
    let mut e = editor(&tmp.0, &[l.clone(), r.clone()]);
    run(&mut e, "", 0..0);
    assert_eq!(channel(&e, 0), scaled(&l, 2.0), "left: gain set by the loudest channel");
    assert_eq!(channel(&e, 1), scaled(&r, 2.0), "right: the same gain, so it peaks at 0.5");
}
