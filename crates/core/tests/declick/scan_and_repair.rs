//! Core DeClicker scan, repair, and Automatic Click Remover tests.

use super::*;

#[test]
fn finds_the_clicks_within_2_ms_and_few_false_regions_on_clean_audio() {
    for (name, clean) in fixtures() {
        let dirty: Vec<Vec<f32>> = clean.iter().map(|c| add_clicks(c)).collect();
        let tmp = TempDir::new(&format!("scan-{name}"));
        let e = editor(&tmp.0, &dirty);
        let cancel = AtomicBool::new(false);
        let got = declick::scan(e.history.current(), 0..0, ChannelMask::ALL, &Params::default(), &cancel).unwrap();
        let tol = 2 * u64::from(RATE) / 1000;
        for ch in 0..2 {
            let found =
                click_plan().iter().filter(|(s, _)| got.regions.iter().any(|r| r.channel == ch && r.start <= s + tol && r.end() + tol >= *s)).count();
            assert!(found >= 18, "{name} ch{ch}: only {found} of 20 clicks found");
        }
        let tmp2 = TempDir::new(&format!("clean-{name}"));
        let e2 = editor(&tmp2.0, &clean);
        let none = declick::scan(e2.history.current(), 0..0, ChannelMask::ALL, &Params::default(), &cancel).unwrap();
        for ch in 0..2 {
            let n = none.regions.iter().filter(|r| r.channel == ch).count();
            assert!(n <= 2, "{name} ch{ch}: {n} false regions");
        }
    }
}

#[test]
fn repair_cuts_the_error_leaves_the_rest_bit_identical_and_is_one_undo() {
    for (name, clean) in fixtures() {
        let dirty: Vec<Vec<f32>> = clean.iter().map(|c| add_clicks(c)).collect();
        let tmp = TempDir::new(&format!("repair-{name}"));
        let mut e = editor(&tmp.0, &dirty);
        let doc = e.history.current().clone();
        let cancel = AtomicBool::new(false);
        let scan = declick::scan(&doc, 0..0, ChannelMask::ALL, &Params::default(), &cancel).unwrap();
        let r = declick::declick(&doc, 0..0, ChannelMask::ALL, &Params::default(), Crossfades::NONE, &cancel).unwrap();
        assert_eq!(r.found, scan.regions.len());
        assert_eq!(r.edit.label, "DeClicker");
        e.history.push_edit(r.edit);
        assert_eq!(e.history.undo_label(), Some("DeClicker"));
        let after = now(&e);
        let (mut before, mut left) = (0.0f64, 0.0f64);
        #[allow(clippy::needless_range_loop)]
        for ch in 0..2 {
            let mut inside = vec![false; FRAMES];
            for reg in scan.regions.iter().filter(|r| r.channel == ch) {
                for i in reg.start..reg.end() {
                    inside[i as usize] = true;
                }
            }
            for (s, w) in click_plan() {
                for i in s as usize..s as usize + w {
                    inside[i] = true;
                }
            }
            for i in 0..FRAMES {
                if inside[i] {
                    let (d0, d1) = (f64::from(dirty[ch][i] - clean[ch][i]), f64::from(after[ch][i] - clean[ch][i]));
                    before += d0 * d0;
                    left += d1 * d1;
                } else {
                    assert_eq!(after[ch][i].to_bits(), dirty[ch][i].to_bits(), "{name} ch{ch} frame {i} must be untouched");
                }
            }
        }
        let (rb, ra) = (before.sqrt(), left.sqrt());
        assert!(ra <= 0.2 * rb, "{name}: error fell from {rb} to {ra}");
        e.history.undo();
        assert_eq!(now(&e), dirty, "{name}: one undo restores the file exactly");
    }
}

#[test]
fn automatic_click_remover_matches_scan_plus_repair_at_the_mapped_settings() {
    let clean = [noise(5), sine(0.3)];
    let dirty: Vec<Vec<f32>> = clean.iter().map(|c| add_clicks(c)).collect();
    let tmp = TempDir::new("auto");
    let mut a = editor(&tmp.0, &dirty);
    let tmp2 = TempDir::new("manual");
    let mut b = editor(&tmp2.0, &dirty);
    let auto = AutoParams { threshold: 60.0, complexity: 40.0 };
    let id = by_name("diagnostics.autoClickRemover").expect("in the action table").id;
    assert!(a.run_auto_click(vec![auto.threshold, auto.complexity], 0..0).unwrap().doc_changed);
    assert_eq!(a.history.undo_label(), Some("Automatic Click Remover"));
    let mapped = auto.to_params();
    assert!(b.run_declick(vec![mapped.sensitivity, mapped.max_width_ms], 0..0).unwrap().doc_changed);
    assert_eq!(b.history.undo_label(), Some("DeClicker"));
    assert_eq!(now(&a), now(&b));
    assert_ne!(now(&a), dirty);
    a.history.undo();
    assert_eq!(now(&a), dirty);
    // The table row runs it with the defaults.
    assert!(a.run(id, 0..0).unwrap().doc_changed);
    let id = by_name("diagnostics.declick").expect("in the action table").id;
    b.history.undo();
    assert!(b.run(id, 0..0).unwrap().doc_changed);
}
