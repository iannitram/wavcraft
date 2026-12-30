//! Tests for plate registration, parameter validation, and wet/dry mix.

use super::*;

#[test]
fn plate_is_registered_with_its_six_settings() {
    let e = effects::find("plate").unwrap();
    assert_eq!(e.name(), "Plate");
    let ids: Vec<_> = e.parameters().iter().map(|p| p.id).collect();
    assert_eq!(ids, ["size", "decay", "damping", "pre_delay", "diffusion", "wet"]);
    let defaults = effects::Params::defaults(e);
    assert_eq!(defaults, [50.0, 2.5, 10000.0, 20.0, 85.0, 30.0]);
    effects::validate(e, &defaults).unwrap();
    assert!(effects::all().iter().any(|x| x.id() == "plate"));
    assert!(effects::all().iter().any(|x| x.id() == "reverb"), "the room reverb is still there");
}

#[test]
fn settings_outside_their_range_are_refused_with_the_range() {
    let e = effects::find("plate").unwrap();
    let ok = effects::Params::defaults(e);
    let with = |i: usize, v: f64| {
        let mut p = ok.clone();
        p[i] = v;
        effects::validate(e, &p)
    };
    let cases: [(usize, f64, f64, &str, &str); 5] = [
        (0, -1.0, 101.0, "size", "0 to 100"),
        (1, 0.05, 25.0, "decay", "0.1 to 20 s"),
        (2, 500.0, 25000.0, "damping", "1000 to 20000 Hz"),
        (3, -1.0, 300.0, "pre_delay", "0 to 250 ms"),
        (4, -1.0, 101.0, "diffusion", "0 to 100"),
    ];
    for (i, low, high, id, range) in cases {
        for v in [low, high] {
            let msg = with(i, v).unwrap_err();
            assert!(msg.contains(id) && msg.contains(range), "{id} = {v}: {msg}");
        }
    }
    let msg = with(5, 101.0).unwrap_err();
    assert!(msg.contains("wet") && msg.contains("0 to 100"), "{msg}");
    assert!(with(5, f64::NAN).is_err());
    assert!(with(1, f64::INFINITY).is_err());
    let msg = effects::validate(e, &ok[..5]).unwrap_err();
    assert!(msg.contains("takes 6 setting"), "{msg}");
    // Text settings go through the same ranges and names.
    assert!(effects::parse_params(e, "decay=25").is_err());
    assert!(effects::parse_params(e, "room_size=50").unwrap_err().contains("no setting"));
    assert_eq!(effects::parse_params(e, "decay=4s pre_delay=0ms wet=100%").unwrap(), [50.0, 4.0, 10000.0, 0.0, 85.0, 100.0]);
}

#[test]
fn wet_zero_returns_the_input_and_wet_full_changes_it() {
    let tmp = TempDir::new("mix");
    let n = RATE as usize;
    let x = noise(n, 3);
    let d = doc(&tmp.0, &[x.clone(), noise(n, 4)]);
    let dry = read(&run("plate", "wet=0%", &d, 0..0), 0);
    assert!(max_diff(&dry, &x) < 1e-6, "wet 0 must pass the input through: {}", max_diff(&dry, &x));
    let wet = read(&run("plate", "wet=100%", &d, 0..0), 0);
    assert!(max_diff(&wet, &x) > 0.05, "wet 100 must differ from the input: {}", max_diff(&wet, &x));
    let half = read(&run("plate", "wet=50%", &d, 0..0), 0);
    assert!(max_diff(&half, &x) > 0.01 && max_diff(&half, &x) < max_diff(&wet, &x) + 0.5, "half wet sits between");
    assert!(max_diff(&half, &wet) > 0.01, "half wet differs from full wet");
}
