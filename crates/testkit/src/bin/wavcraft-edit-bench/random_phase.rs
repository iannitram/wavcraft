//! Random-edit benchmark phase, history push timing, undo-all, and bit-identity verification.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use wavcraft_core::History;
use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades};
use wavcraft_core::store::Store;
use wavcraft_testkit::{DEFAULT_SEED, RandomEdit, Rng, content_hash, random_edit};

use super::fmt::{gb, ms};
use super::memory;

/// Execute `edits` random edits, measure history push and undo-all costs, and verify bit identity.
pub(super) fn run_random_phase(h: &mut History, store: &Store, rate: u64, edits: usize, want: u64, total: Instant) -> Result<(), String> {
    let mut rng = Rng::new(DEFAULT_SEED, "task-04-long");
    let mut clipboard = None;
    let mut done: Vec<RandomEdit> = Vec::new();
    let t = Instant::now();
    for _ in 0..edits {
        done.push(random_edit(h, &mut rng, Crossfades::default(), 60 * rate, &mut clipboard).map_err(|e| e.to_string())?);
    }
    println!("{edits} random edits: {:.2} s", t.elapsed().as_secs_f64());
    if !done.is_empty() {
        let mut by: BTreeMap<&str, Vec<Duration>> = BTreeMap::new();
        for e in &done {
            by.entry(e.label.as_str()).or_default().push(e.edit);
        }
        for (label, mut times) in by {
            times.sort();
            println!(
                "  {label:>14}: {:3}, median {}, slowest {}",
                times.len(),
                ms(times[times.len() / 2]),
                ms(*times.last().unwrap_or(&Duration::ZERO))
            );
        }
        let mut push: Vec<Duration> = done.iter().map(|e| e.push).collect();
        push.sort();
        let last = done.last().map(|e| (e.behind, e.push));
        println!(
            "  push: median {}, slowest {}; last push ({:?} steps behind): {:?}",
            ms(push[push.len() / 2]),
            ms(*push.last().unwrap_or(&Duration::ZERO)),
            last.map(|l| l.0),
            last.map(|l| ms(l.1))
        );
        if let Some((i, e)) = done.iter().enumerate().max_by_key(|(_, e)| e.push) {
            println!("  slowest push: edit {i} ({}, {} steps behind)", e.label, e.behind);
        }
    } else {
        println!("  no edits run");
    }
    // One more push, timed on its own, with every step behind it.
    let behind = h.cursor();
    let now_len = h.current().len_frames();
    println!("  document now {now_len} frames, {} pieces per channel", h.current().piece_count(0));
    let ed = edit::delete(h.current(), now_len / 3..now_len / 3 + rate, ChannelMask::ALL, Crossfades::default()).map_err(|e| e.to_string())?;
    let t = Instant::now();
    let dropped = h.push_edit(ed);
    println!("  push of a 1 s Delete with {behind} steps behind it: {} ({dropped} dropped)", ms(t.elapsed()));
    h.undo().ok_or("undo")?;
    store.flush().map_err(|e| e.to_string())?;
    let m = memory::read();
    println!(
        "after {edits} edits, history kept ({} steps, {} dropped): working set {}, peak {}; store on disk {}, live {}, history holds {} beyond the current state",
        h.steps().len(),
        h.dropped_total(),
        gb(m.now),
        gb(m.peak),
        gb(Some(store.bytes_on_disk())),
        gb(Some(store.bytes_live())),
        gb(Some(h.held_bytes()))
    );
    let t = Instant::now();
    let mut slowest = Duration::ZERO;
    loop {
        let u = Instant::now();
        if h.undo().is_none() {
            break;
        }
        slowest = slowest.max(u.elapsed());
    }
    println!("undo all: {}, slowest {}", ms(t.elapsed()), ms(slowest));
    let got = content_hash(h.current()).map_err(|e| e.to_string())?;
    println!("bit-identical to the opened file after undo all: {}", got == want);
    println!("total: {:.1} s", total.elapsed().as_secs_f64());
    if got != want {
        return Err("undo all is not bit-identical".into());
    }
    Ok(())
}
