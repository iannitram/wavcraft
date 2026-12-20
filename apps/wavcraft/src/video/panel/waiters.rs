//! Control-channel waiter map for pending video frame requests.

use std::collections::HashMap;
use std::sync::mpsc::Sender;

/// Control-channel bookkeeping: who is waiting for which picture.
#[derive(Default)]
pub struct Waiters(HashMap<u64, Sender<String>>);

impl Waiters {
    /// Register a reply channel for request sequence `seq`.
    pub fn add(&mut self, seq: u64, reply: Sender<String>) {
        self.0.insert(seq, reply);
    }

    /// Send `text` to the waiter for `seq`, if one is still registered.
    pub fn answer(&mut self, seq: u64, text: String) {
        if let Some(r) = self.0.remove(&seq) {
            let _ = r.send(text);
        }
    }

    /// Reply to every pending waiter with `text` and clear the map.
    pub fn fail_all(&mut self, text: &str) {
        for (_, r) in self.0.drain() {
            let _ = r.send(text.to_string());
        }
    }
}
