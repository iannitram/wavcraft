use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::format::{numbers_text, secs};
use super::{INFO_AFTER, STALL_AFTER, STALL_EVERY};

struct Active {
    name: &'static str,
    thread: String,
    start: Instant,
    stage: &'static str,
    stage_start: Instant,
    numbers: Vec<(&'static str, f64)>,
    times: Vec<(&'static str, Duration)>,
    last_warning: Option<Instant>,
}

/// The scopes in progress, and the clock-free logic around them (tests pass their own instants).
#[derive(Default)]
pub struct Watch {
    active: Mutex<HashMap<u64, Active>>,
}

impl Watch {
    pub fn enter_at(&self, id: u64, name: &'static str, thread: &str, now: Instant) {
        let a = Active {
            name,
            thread: thread.to_owned(),
            start: now,
            stage: "start",
            stage_start: now,
            numbers: Vec::new(),
            times: Vec::new(),
            last_warning: None,
        };
        self.active.lock().unwrap_or_else(PoisonError::into_inner).insert(id, a);
    }

    pub fn stage_at(&self, id: u64, stage: &'static str, numbers: &[(&'static str, f64)], now: Instant) {
        let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(a) = active.get_mut(&id) else { return };
        let spent = now.saturating_duration_since(a.stage_start);
        add_time(&mut a.times, a.stage, spent);
        a.stage = stage;
        a.stage_start = now;
        a.numbers = numbers.to_vec();
    }

    /// The scope ended: its closing line (level, text), or `None` for an unknown id.
    /// `stage: import took 12.4 s (start 0.0 s, parse 0.3 s, relink 12.1 s)`
    pub fn leave_at(&self, id: u64, now: Instant) -> Option<(log::Level, String)> {
        let mut a = self.active.lock().unwrap_or_else(PoisonError::into_inner).remove(&id)?;
        let spent = now.saturating_duration_since(a.stage_start);
        add_time(&mut a.times, a.stage, spent);
        let total = now.saturating_duration_since(a.start);
        let mut text = format!("stage: {} took {} (", a.name, secs(total));
        for (i, (stage, t)) in a.times.iter().enumerate() {
            let _ = write!(text, "{}{stage} {}", if i == 0 { "" } else { ", " }, secs(*t));
        }
        text.push(')');
        text.push_str(&numbers_text(&a.numbers));
        let level = if a.last_warning.is_some() {
            log::Level::Warn
        } else if total >= INFO_AFTER {
            log::Level::Info
        } else {
            log::Level::Debug
        };
        Some((level, text))
    }

    /// Warnings due at `now` for scopes past [`STALL_AFTER`]; `log` names the log file.
    pub fn check_at(&self, now: Instant, log: Option<&Path>) -> Vec<String> {
        let mut out = Vec::new();
        let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        let mut ids: Vec<u64> = active.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            let Some(a) = active.get_mut(&id) else { continue };
            let running = now.saturating_duration_since(a.start);
            let due = match a.last_warning {
                None => running >= STALL_AFTER,
                Some(t) => now.saturating_duration_since(t) >= STALL_EVERY,
            };
            if !due {
                continue;
            }
            a.last_warning = Some(now);
            let in_stage = now.saturating_duration_since(a.stage_start);
            let log = log.map(|p| format!("; log: {}", p.display())).unwrap_or_default();
            out.push(format!(
                "stage: {} still running after {}, in stage \"{}\" for {}{} (thread {}{log})",
                a.name,
                secs(running),
                a.stage,
                secs(in_stage),
                numbers_text(&a.numbers),
                a.thread
            ));
        }
        out
    }
}

fn add_time(times: &mut Vec<(&'static str, Duration)>, stage: &'static str, d: Duration) {
    match times.iter_mut().find(|(s, _)| *s == stage) {
        Some((_, t)) => *t = t.saturating_add(d),
        None => times.push((stage, d)),
    }
}
