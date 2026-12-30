//! Full-file equivalence, skipped-run reporting, and declicker subset repair tests.

use std::sync::atomic::AtomicBool;

use wavcraft_core::diagnostics::{Tool, declick, declip};
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};

use super::{TempDir, clipped_sine, editor, now};

#[test]
fn repairing_every_region_equals_the_whole_file_repair() {
    let data = clipped_sine();
    let tmp = TempDir::new("all");
    let mut a = editor(&tmp.0.join("a"), &data);
    let mut b = editor(&tmp.0.join("b"), &data);
    let cancel = AtomicBool::new(false);
    let params = declip::Params::default();
    let whole = declip::declip(&a.history.current().clone(), 0..0, ChannelMask::ALL, &params, Crossfades::NONE, &cancel).unwrap();
    a.history.push_edit(whole.edit);
    let tool = Tool::DeClip(params);
    let doc = b.history.current().clone();
    let found = tool.scan(&doc, 0..0, ChannelMask::ALL, &cancel).unwrap();
    assert_eq!(found.regions.len(), whole.found);
    let r = tool.repair(&doc, &found.regions, Crossfades::NONE, &cancel).unwrap();
    b.history.push_edit(r.edit);
    assert_eq!(now(&a), now(&b));
}

#[test]
fn skipped_reports_the_runs_that_cannot_be_redrawn() {
    // A held level longer than the repair cap, and a run at the very start of the file.
    let mut ch: Vec<f32> = (0..20_000).map(|n| 0.3 * (n as f32 * 0.05).sin()).collect();
    for s in ch.iter_mut().take(5) {
        *s = 1.0;
    }
    for s in &mut ch[5_000..5_000 + 400] {
        *s = 1.0;
    }
    for s in &mut ch[10_000..10_006] {
        *s = 1.0;
    }
    let tmp = TempDir::new("skipped");
    let e = editor(&tmp.0, &[ch]);
    let doc = e.history.current().clone();
    let cancel = AtomicBool::new(false);
    let tool = Tool::DeClip(declip::Params::default());
    let found = tool.scan(&doc, 0..0, ChannelMask::ALL, &cancel).unwrap();
    assert_eq!(found.regions.len(), 3);
    assert_eq!(tool.skipped(&doc, &found.regions, &cancel).unwrap(), vec![true, true, false]);
    let r = tool.repair(&doc, &found.regions, Crossfades::NONE, &cancel).unwrap();
    assert_eq!((r.repaired, r.skipped), (1, 2));
}

#[test]
fn the_declicker_repairs_a_subset_too() {
    let mut ch: Vec<f32> = (0..30_000).map(|n| 0.4 * (n as f32 * 0.03).sin()).collect();
    for &at in &[5_000usize, 15_000, 25_000] {
        ch[at] += 0.5;
        ch[at + 1] -= 0.4;
    }
    let tmp = TempDir::new("declick");
    let mut e = editor(&tmp.0, &[ch.clone()]);
    let doc = e.history.current().clone();
    let cancel = AtomicBool::new(false);
    let tool = Tool::DeClick(declick::Params::default());
    let found = tool.scan(&doc, 0..0, ChannelMask::ALL, &cancel).unwrap();
    assert!(found.regions.len() >= 3, "found {}", found.regions.len());
    let one = vec![found.regions[1]];
    let r = tool.repair(&doc, &one, Crossfades::NONE, &cancel).unwrap();
    assert_eq!(r.edit.label, "DeClicker");
    e.history.push_edit(r.edit);
    let after = now(&e).remove(0);
    let (lo, hi) = (one[0].start as usize, one[0].end() as usize);
    for (i, (x, y)) in ch.iter().zip(&after).enumerate() {
        if i < lo || i >= hi {
            assert_eq!(x.to_bits(), y.to_bits(), "frame {i}");
        }
    }
    assert!(ch[lo..hi] != after[lo..hi]);
}
