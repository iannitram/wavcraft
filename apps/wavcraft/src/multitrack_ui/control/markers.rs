//! Session marker control verbs (`SMARKER`).

use wavcraft_core::multitrack::MtError;

use super::super::state::MtView;
use super::{no_session, word};

impl MtView {
    /// `SMARKER add <t> [end]` | `rename <i> <name>` | `delete <i>` | `next` | `prev` | `playhead <t>`
    /// | `select <a> <b>` | `addhere` | `addsel` | `state` (session markers, f110; `<i>` counts from 1).
    pub(super) fn smarker_control(&mut self, w: &[String]) -> Result<String, MtError> {
        let usage = || {
            Err(MtError(
                "usage: SMARKER add <t> [end] | rename <i> <name> | delete <i> | next | prev | playhead <t> | select <a> <b> | addhere | addsel | state"
                    .into(),
            ))
        };
        let mt = self.mt.as_mut().ok_or_else(no_session)?;
        let num = |i: usize| word(w, i).parse::<f64>().map_err(|_| MtError(format!("{:?} is not a number of seconds", word(w, i))));
        let pos = |i: usize| word(w, i).parse::<usize>().map_err(|_| MtError(format!("{:?} is not a marker number", word(w, i))));
        match (word(w, 0), w.len()) {
            ("add", 2 | 3) => {
                let end = if w.len() == 3 { Some(num(2)?) } else { None };
                let i = mt.add_marker(None, num(1)?, end)?;
                Ok(format!("OK index={i} markers={}", mt.marker_count()))
            }
            ("addhere", 1) => Ok(format!("OK index={} markers={}", mt.add_marker_at_playhead()?, mt.marker_count())),
            ("addsel", 1) => Ok(format!("OK index={} markers={}", mt.add_marker_from_selection()?, mt.marker_count())),
            ("rename", 3) => mt.rename_marker(pos(1)?, word(w, 2)).map(|()| "OK".into()),
            ("delete", 2) => mt.delete_marker(pos(1)?).map(|()| format!("OK markers={}", mt.marker_count())),
            ("next", 1) => Ok(format!("OK index={} playhead={}", mt.next_marker()?, mt.playhead_seconds())),
            ("prev", 1) => Ok(format!("OK index={} playhead={}", mt.prev_marker()?, mt.playhead_seconds())),
            ("playhead", 2) => mt.set_playhead(num(1)?).map(|()| "OK".into()),
            ("select", 3) => mt.set_selection(num(1)?, num(2)?).map(|()| "OK".into()),
            ("state", 1) => Ok(format!("OK {}", mt.markers_state_json())),
            _ => usage(),
        }
    }
}
