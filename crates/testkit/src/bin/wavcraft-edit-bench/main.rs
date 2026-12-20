//! `wavcraft-edit-bench FILE [--cache-mb N] [--sessions DIR] [--edits N]`: task 04's measures.
//!
//! On a long file (the 3-hour kit file): Cut one hour out of the middle, undo it, paste the hour
//! back; `replace_range` (a gain) over 1 minute and over the whole file; then N random edits
//! (default 200) pushed on the history, with the push time; the working set after them; undo all
//! and a check that the samples are bit-identical to the opened file.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod fmt;
#[path = "../wavcraft-bench/memory.rs"]
mod memory;
mod random_phase;

use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use wavcraft_core::History;
use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades, PasteAt};
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::store::StoreOptions;
use wavcraft_testkit::content_hash;

use self::fmt::{fail, gain, gb, mb, ms, now_bytes, parse_args};

/// Binary entry point: runs the benchmark and exits non-zero on error.
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&e),
    }
}

/// Run the cut/paste, `replace_range`, random-edit, and undo-all verification phases.
fn run() -> Result<(), String> {
    let cfg = parse_args()?;
    let total = Instant::now();
    let rest = memory::read();
    println!("file: {}; block cache {} MB; working set at rest: {}", cfg.path.display(), cfg.cache_mb, gb(rest.now));
    let opts = OpenOptions {
        sessions_root: cfg.sessions,
        store: StoreOptions { cache_bytes: cfg.cache_mb << 20, ..StoreOptions::default() },
        ..OpenOptions::default()
    };
    let t = Instant::now();
    let doc = open(&cfg.path, &opts, &mut |_| {}, &AtomicBool::new(false)).map_err(|e| e.to_string())?;
    let store = doc.store().clone();
    store.flush().map_err(|e| e.to_string())?;
    let (len, rate) = (doc.len_frames(), u64::from(doc.sample_rate()));
    println!(
        "open: {:.2} s, {len} frames, {} pieces per channel, store {}",
        t.elapsed().as_secs_f64(),
        doc.piece_count(0),
        gb(Some(store.bytes_on_disk()))
    );
    let t = Instant::now();
    let want = content_hash(&doc).map_err(|e| e.to_string())?;
    println!("hash of the opened document: {:.2} s", t.elapsed().as_secs_f64());
    let cap = History::default_cap(store.dir());
    println!("history disk cap: {}", gb(Some(cap)));
    let mut h = History::new(doc, cap);

    // Cut one hour out of the middle, with and without crossfades.
    let hour = 3_600 * rate;
    let mid = (len / 2).saturating_sub(hour / 2)..(len / 2).saturating_sub(hour / 2) + hour;
    for (name, xf) in [("crossfades 0", Crossfades::NONE), ("default crossfades", Crossfades::default())] {
        let disk = store.bytes_on_disk();
        let t = Instant::now();
        let (_ed, _clip) = edit::cut(h.current(), mid.clone(), ChannelMask::ALL, xf).map_err(|e| e.to_string())?;
        let cut = t.elapsed();
        store.flush().map_err(|e| e.to_string())?;
        println!("cut 1 h from the middle ({name}): {}, store grew {} bytes", ms(cut), store.bytes_on_disk().saturating_sub(disk));
    }
    let t = Instant::now();
    let (ed, clip) = edit::cut(h.current(), mid.clone(), ChannelMask::ALL, Crossfades::default()).map_err(|e| e.to_string())?;
    let t_cut = t.elapsed();
    let t = Instant::now();
    h.push_edit(ed);
    let t_push = t.elapsed();
    let t = Instant::now();
    h.undo().ok_or("undo")?;
    let t_undo = t.elapsed();
    h.redo().ok_or("redo")?;
    let t = Instant::now();
    let ed = edit::paste(h.current(), PasteAt::Insert(mid.start), &clip, ChannelMask::ALL, Crossfades::default()).map_err(|e| e.to_string())?;
    let t_paste = t.elapsed();
    h.push_edit(ed);
    println!("cut + push: {} + {}; undo of the cut: {}; paste the hour back: {}", ms(t_cut), ms(t_push), ms(t_undo), ms(t_paste));
    println!("pieces per channel after paste-back: {}", h.current().piece_count(0));
    while h.undo().is_some() {}
    drop(clip);

    // replace_range over 1 minute, both channels.
    for (name, range) in [("1 minute", 3_600 * rate..3_660 * rate), ("the whole file", 0..len)] {
        let disk = store.bytes_on_disk();
        let mem = now_bytes();
        let t = Instant::now();
        let ed = gain(h.current(), range, 0.5).map_err(|e| e.to_string())?;
        let took = t.elapsed();
        store.flush().map_err(|e| e.to_string())?;
        let m = memory::read();
        println!(
            "replace_range over {name} (gain, both channels): {:.3} s, store grew {}, working set {} ({} vs before), peak working set so far {}",
            took.as_secs_f64(),
            gb(Some(store.bytes_on_disk().saturating_sub(disk))),
            gb(m.now),
            mb(i128::from(m.now.unwrap_or(0)) - mem),
            gb(m.peak)
        );
        h.push_edit(ed);
        h.undo().ok_or("undo")?;
    }

    random_phase::run_random_phase(&mut h, &store, rate, cfg.edits, want, total)
}
