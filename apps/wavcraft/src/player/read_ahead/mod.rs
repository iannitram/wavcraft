//! Background read-ahead thread that feeds the lock-free ring buffer in play order.

mod feed;
mod fill;

use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use wavcraft_core::DocState;

use super::state::{Command, RING_CHANNELS, Shared, rebuild_resampler};
use feed::Feed;

#[cfg(test)]
pub(super) use feed::begin;
#[cfg(test)]
pub(super) use fill::fill_all;

/// The read-ahead thread: owns the document, primes the ring on a play and keeps it topped up
/// while playing. Ends when the player is dropped.
pub(super) fn read_ahead(shared: &Shared, inbox: &Receiver<Command>) {
    let mut state: Option<DocState> = None;
    let mut feed: Option<Feed> = None;
    loop {
        let wait = if feed.is_some() && shared.snapshot().playing { Duration::from_millis(3) } else { Duration::from_secs(3600) };
        match inbox.recv_timeout(wait) {
            Ok(Command::Document(doc)) => {
                feed = None;
                shared.rate.store(doc.as_ref().map_or(0, DocState::sample_rate), Ordering::Release);
                shared.channels.store(doc.as_ref().map_or(0, |d| d.channel_count().min(RING_CHANNELS) as u32), Ordering::Release);
                state = doc;
                rebuild_resampler(shared);
            }
            Ok(Command::Rebuild) => rebuild_resampler(shared),
            Ok(Command::Play { generation }) => {
                feed = state.as_ref().map(|s| feed::begin(shared, s, generation));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if shared.snapshot().playing
            && let Some(f) = &feed
        {
            fill::fill_all(shared, f);
        }
    }
}
