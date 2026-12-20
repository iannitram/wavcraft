use std::fs;

use super::*;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wavcraft-presets-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

#[test]
fn effect_presets_save_load_list_delete() {
    let dir = temp("effect");
    let p = Presets::at(&dir);
    assert_eq!(p.list("gain").unwrap(), Vec::<String>::new());
    p.save_effect("gain", "quiet one", &[-12.5]).unwrap();
    p.save_effect("gain", "a", &[3.0]).unwrap();
    assert_eq!(p.list("gain").unwrap(), vec!["a".to_string(), "quiet one".to_string()]);
    assert_eq!(p.load_effect("gain", "quiet one").unwrap(), vec![-12.5]);
    p.save_effect("gain", "a", &[4.0]).unwrap();
    assert_eq!(p.load_effect("gain", "a").unwrap(), vec![4.0], "saving again replaces");
    p.delete("gain", "a").unwrap();
    assert!(p.load_effect("gain", "a").unwrap_err().contains("no preset"));
    assert!(p.delete("gain", "a").is_err());
    assert!(p.save_effect("gain", "x", &[999.0]).is_err(), "out of range");
    assert!(p.save_effect("nonesuch", "x", &[]).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn names_cannot_escape_the_folder() {
    let dir = temp("names");
    let p = Presets::at(&dir);
    for bad in ["", "../x", "a/b", "a\\b", ".hidden", " lead", "x".repeat(65).as_str(), "a:b"] {
        assert!(p.save_effect("gain", bad, &[0.0]).is_err(), "{bad:?}");
    }
    assert!(!dir.exists(), "nothing was written");
}

#[test]
fn rack_presets_round_trip() {
    let dir = temp("rack");
    let p = Presets::at(&dir);
    let mut r = RackConfig::new();
    r.set_slot(0, "invert", None).unwrap();
    r.set_slot(2, "gain", Some(vec![-6.5])).unwrap();
    r.set_slot_power(2, false).unwrap();
    r.set_input_db(-3.0).unwrap();
    r.set_mix(40.0).unwrap();
    p.save_rack("mine", &r).unwrap();
    assert_eq!(p.load_rack("mine").unwrap(), r);
    assert_eq!(p.list(RACK).unwrap(), vec!["mine".to_string()]);
    p.delete(RACK, "mine").unwrap();
    assert!(p.load_rack("mine").is_err());
    fs::create_dir_all(dir.join(RACK)).unwrap();
    fs::write(dir.join(RACK).join("broken.preset"), "slot=gain on gain_db=900\n").unwrap();
    assert!(p.load_rack("broken").is_err());
    let _ = fs::remove_dir_all(&dir);
}
