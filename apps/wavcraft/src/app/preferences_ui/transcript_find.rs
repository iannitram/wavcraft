//! Transcript match lookup and find-bar navigation.

use crate::app::*;

impl WaveApp {
    /// The L5.5 search: the query's matches in the open document's transcript, as word-index
    /// ranges in [`wavcraft_core::transcript::search::find`]'s order. Empty with no file or no
    /// transcript, so a cleared query highlights nothing.
    pub(in crate::app) fn transcript_matches(&self) -> Vec<Range<usize>> {
        self.editor
            .as_ref()
            .and_then(|e| e.history.current().transcript())
            .map_or_else(Vec::new, |t| wavcraft_core::transcript::search::find(t, &self.transcript_query))
    }

    /// Per word, whether it is in one of the query's matches (L5.5): what the Transcript panel
    /// highlights.
    pub(in crate::app) fn transcript_matched(&self) -> Vec<bool> {
        let words = self.editor.as_ref().map_or(0, |e| e.history.current().transcript().map_or(0, |t| t.words.len()));
        let mut matched = vec![false; words];
        for m in self.transcript_matches() {
            for i in m {
                if let Some(slot) = matched.get_mut(i) {
                    *slot = true;
                }
            }
        }
        matched
    }

    /// The answer to `TRANSCRIPT find <text>` (L5.5): the query's match count, and the panel's
    /// query set to it, so the matches are highlighted and the chosen match cleared (the first
    /// Next goes to the first match, the first Previous to the last).
    pub(in crate::app) fn transcript_find(&mut self, query: &str) -> String {
        if self.editor.is_none() {
            return "ERR no file is open".to_string();
        }
        if self.editor.as_ref().and_then(|e| e.history.current().transcript()).is_none() {
            return "ERR the document has no transcript".to_string();
        }
        let count = self
            .editor
            .as_ref()
            .and_then(|e| e.history.current().transcript())
            .map_or(0, |t| wavcraft_core::transcript::search::find(t, query).len());
        self.transcript_query = query.to_string();
        self.transcript_find_row = None;
        format!("OK matches={count}")
    }

    /// `transcript.find_next` (`forward`) or `transcript.find_prev` (L5.5): put the cursor at the
    /// next or previous match's first word's start. With no match chosen yet, Next goes to the
    /// first match and Previous to the last; at either end the walk wraps.
    pub(in crate::app) fn transcript_find_nav(&mut self, forward: bool) -> Result<bool, String> {
        let Some(transcript) = self.editor.as_ref().and_then(|e| e.history.current().transcript()).cloned() else {
            return Err("the document has no transcript".to_string());
        };
        let matches = wavcraft_core::transcript::search::find(&transcript, &self.transcript_query);
        if matches.is_empty() {
            return Err("no matches to go to".to_string());
        }
        let target = match self.transcript_find_row {
            None => {
                if forward {
                    0
                } else {
                    matches.len() - 1
                }
            }
            Some(row) => {
                let from = matches[row.min(matches.len() - 1)].start;
                if forward {
                    wavcraft_core::transcript::search::next_match(&matches, from).unwrap_or(0)
                } else {
                    wavcraft_core::transcript::search::prev_match(&matches, from).unwrap_or(matches.len() - 1)
                }
            }
        };
        let Some(word) = transcript.words.get(matches[target].start) else {
            return Err("no matches to go to".to_string());
        };
        let frames = self.doc.as_ref().map_or(0, Document::frames);
        self.selection = Selection::at((word.start as usize).min(frames));
        self.transcript_find_row = Some(target);
        Ok(false)
    }
}
