//! Transcript word tracking, lane replies, finding playback, and click/select handling.

use crate::app::*;

impl WaveApp {
    /// The word under the playhead, for `TRANSCRIPT state`'s `current=` (L2.3). Runs each frame so
    /// the index is fresh by the time a `state` line is answered; the playhead is read the same way
    /// `STATE` reads it.
    pub(in crate::app) fn track_transcript_word(&mut self) {
        self.transcript_tracked = true;
        let playhead = if self.playhead_live() { self.player.position() } else { self.head_scrub.pos.unwrap_or(self.selection.start()) };
        let current = self.editor.as_ref().and_then(|e| e.history.current().transcript()).and_then(|t| t.word_at(playhead as u64));
        self.transcript_current = current;
    }

    /// The `TRANSCRIPT lane` reply (L2.6): the width of the lane as last drawn and the boxes the
    /// current view's words get in it, in the order `lane_boxes` gives.
    pub(in crate::app) fn transcript_lane_reply(&self) -> String {
        let width = self.transcript_lane_width.max(1);
        let start = self.view.start.max(0.0).round() as u64;
        let end = self.view.end(self.editor_width.max(1.0)).max(0.0).round() as u64;
        let boxes = self
            .editor
            .as_ref()
            .and_then(|e| e.history.current().transcript())
            .map(|t| wavcraft_core::transcript::lane_boxes(&t.words, start, end, width))
            .unwrap_or_default();
        let first = boxes.first().map(|&(x0, x1, _)| format!(" first={x0}-{x1}")).unwrap_or_default();
        format!("OK width={width} boxes={}{first}", boxes.len())
    }

    /// Select and play finding `row_index` from the finished Episode Check (shared by `CHECK click`,
    /// `CHECK pin`, and clicking a finding pin on the Episode Map).
    pub(in crate::app) fn select_and_play_finding(&mut self, verb: &str, row_index: Option<usize>) -> String {
        let Some(doc) = self.doc.as_ref() else {
            return format!("ERR CHECK {verb} needs a file open");
        };
        let Some(report) = self.check_run.report_for(self.doc_id) else {
            return format!("ERR CHECK {verb} needs a finished check");
        };
        let rows = wavcraft_core::check::list::rows(report, doc.sample_rate());
        let Some(row) = row_index.and_then(|i| rows.get(i)) else {
            let last = rows.len().checked_sub(1).map_or_else(|| "-1".to_string(), |i| i.to_string());
            return format!("ERR CHECK {verb} <row>, 0 to {last}");
        };
        let frames = doc.frames() as u64;
        let start = row.range.start.min(frames) as usize;
        let end = row.range.end.min(frames) as usize;
        self.selection = Selection { anchor: start, head: end };
        self.check_row = row_index;
        if self.player.is_playing() {
            self.stop_play();
        }
        self.start_play();
        format!("OK selection={}-{} playing={}", self.selection.start(), self.selection.end(), u8::from(self.player.is_playing()))
    }

    /// The L2.3 click shared by `TRANSCRIPT click <i>` and a click on a lane box: put the cursor at
    /// the start of word `i`, mark it current, and leave playback alone.
    pub(in crate::app) fn transcript_click(&mut self, i: usize) -> String {
        let found = self.editor.as_ref().and_then(|e| e.history.current().transcript()).map(|t| t.words.get(i).map(|w| (w.start, w.end)));
        match found {
            Some(Some((start, end))) => {
                let frames = self.doc.as_ref().map_or(0, Document::frames);
                self.selection = Selection::at((start as usize).min(frames));
                self.transcript_tracked = true;
                self.transcript_current = Some(i);
                format!("OK word={i} start={start} end={end}")
            }
            Some(None) => format!("ERR no word {i}"),
            None => "ERR no transcript".to_string(),
        }
    }

    /// The L3.5 select shared by `TRANSCRIPT select <i> <j>` and a drag over the panel's words:
    /// set the time selection to the words' `range_of` (the first word's start to the last word's
    /// end, the indices in either order), so Delete and Cut run on it as the ordinary edits.
    /// Starts no playback and moves no cursor.
    pub(in crate::app) fn transcript_select(&mut self, first: usize, last: usize) -> String {
        let Some(transcript) = self.editor.as_ref().and_then(|e| e.history.current().transcript()) else {
            return "ERR no transcript".to_string();
        };
        let range = transcript.range_of(first, last);
        let frames = self.doc.as_ref().map_or(0, Document::frames);
        let start = (range.start as usize).min(frames);
        let end = (range.end as usize).min(frames);
        self.selection = Selection { anchor: start, head: end };
        format!("OK selection={start}-{end}")
    }
}
