//! Window › Transcript (L2.4): draws the open document's transcript words wrapped in order,
//! highlights the current word, and reports a clicked word's index. A drag over words (L3.5,
//! #1663) reports the first and last word indices dragged over, so `app.rs` can set the time
//! selection to the words' `range_of` (`TRANSCRIPT select <i> <j>`). The filler and pause finder
//! (L4.5, #1665) is drawn under the words, outside their scroll area: [`finder_rows`] works the rows out of the transcript,
//! [`show_finder`] draws them with the window's [`Finder`] state and reports what was asked for.

mod finder;
mod finder_ui;
mod words;

#[cfg(test)]
mod finder_tests;
#[cfg(test)]
#[path = "transcript_panel_tests.rs"]
mod tests;

pub use finder::{Finder, FinderAction, finder_rows};
#[cfg(test)]
pub use finder_ui::show_finder;
pub use finder_ui::words_and_finder;
