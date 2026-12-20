//! The Playlist panel (A188-A190) and the runner that plays it through the existing player:
//! each range in order, its loops, then the next. The list logic is `wavcraft_core::Playlist`.
//!
//! The playlist lives in the window's session: it is not saved in the WAV and is cleared when
//! another file is opened.

mod control;
mod ui;

use std::ops::Range;

use wavcraft_core::{Markers, Playlist};

use crate::player::Player;

/// A playlist being played: the ranges still to go and the one now sounding.
struct Run {
    seq: Vec<Range<u64>>,
    next: usize,
    /// The range the player was last given, if it really started (there may be no device).
    current: Option<Range<u64>>,
}

#[derive(Default)]
pub struct PlaylistUi {
    pub list: Playlist,
    run: Option<Run>,
    /// Every range handed to the player by the last run, in order (checked by `PLAYLIST state`).
    pub played: Vec<Range<u64>>,
    /// The row picked in the panel.
    pick: Option<usize>,
    /// The marker (by position) the "Add" selector offers.
    add_index: usize,
}

/// What the panel asks the window to do.
#[derive(Default)]
pub struct PanelOut {
    pub play: bool,
    pub stop: bool,
}

impl PlaylistUi {
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    /// Forget the list and any run (another file was opened).
    pub fn reset(&mut self) {
        *self = PlaylistUi::default();
    }

    pub fn cancel(&mut self) {
        self.run = None;
    }

    /// Start playing from the first item. False when there is nothing to play.
    pub fn start(&mut self, markers: &Markers, frames: u64) -> bool {
        let seq = self.list.sequence(markers, frames);
        if seq.is_empty() {
            return false;
        }
        self.played.clear();
        self.run = Some(Run { seq, next: 0, current: None });
        true
    }

    /// Called every frame: when the player has finished a range, hand it the next one. A player
    /// that stopped before its range ended (the user stopped it) ends the run.
    pub fn tick(&mut self, player: &mut Player) {
        let Some(run) = self.run.as_mut() else { return };
        if player.is_playing() {
            return;
        }
        if let Some(cur) = run.current.take()
            && player.position() + 1 < cur.end as usize
        {
            self.run = None;
            return;
        }
        let Some(range) = run.seq.get(run.next).cloned() else {
            self.run = None;
            return;
        };
        run.next += 1;
        player.play(range.start as usize, range.end as usize);
        self.played.push(range.clone());
        // With no output device nothing starts: the run still walks the list.
        run.current = player.is_playing().then_some(range);
    }
}
