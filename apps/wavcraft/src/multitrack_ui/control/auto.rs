//! Automation lane control verbs (`AUTO`).

use wavcraft_core::multitrack::automation::parse_param;
use wavcraft_core::multitrack::soundcraft_model::{AutoParam, TrackId};
use wavcraft_core::multitrack::{MtError, Multitrack};

use super::super::state::MtView;
use super::{no_session, word};

impl MtView {
    /// One control line for `AUTO`: add / move / delete / thin / show / state (f109).
    pub(super) fn auto_control(&mut self, w: &[String]) -> Result<String, MtError> {
        let usage = || {
            Err(MtError(
                "usage: AUTO add <track> <param> <t> <v> | move <track> <param> <i> <t> <v> | delete <track> <param> <i> | thin <track> <param> <tol> | show <track> <param>|off | state"
                    .into(),
            ))
        };
        let num = |i: usize, what: &str| word(w, i).parse::<f64>().map_err(|_| MtError(format!("{what} is a number")));
        let mt = self.mt.as_mut().ok_or_else(no_session)?;
        let verb = word(w, 0);
        if verb == "state" && w.len() == 1 {
            let shown: Vec<(TrackId, AutoParam)> = self.lanes.iter().map(|(i, p)| (*i, p.clone())).collect();
            return Ok(format!("OK {}", mt.automation_state(&shown)));
        }
        if w.len() < 3 {
            return usage();
        }
        let id = mt.find_track(word(w, 1))?;
        if verb == "show" && w.len() == 3 {
            if word(w, 2) == "off" {
                self.lanes.remove(&id);
            } else {
                self.lanes.insert(id, parse_param(word(w, 2))?);
            }
            self.show = true;
            return Ok("OK".into());
        }
        let param = parse_param(word(w, 2))?;
        let index = |i: usize| word(w, i).parse::<usize>().map_err(|_| MtError("<i> is a point number from 0".into()));
        let count = |mt: &Multitrack| mt.lane(id, &param).map_or(0, |l| l.points.len());
        match (verb, w.len()) {
            ("add", 5) => {
                let i = mt.automation_add(id, &param, num(3, "<t>")?, num(4, "<v>")? as f32)?;
                Ok(format!("OK index={i} points={}", count(mt)))
            }
            ("move", 6) => {
                let i = mt.automation_move(id, &param, index(3)?, num(4, "<t>")?, num(5, "<v>")? as f32)?;
                Ok(format!("OK index={i} points={}", count(mt)))
            }
            ("delete", 4) => {
                mt.automation_delete(id, &param, index(3)?)?;
                Ok(format!("OK points={}", count(mt)))
            }
            ("thin", 4) => {
                let n = mt.automation_thin(id, &param, num(3, "<tol>")? as f32)?;
                Ok(format!("OK removed={n} points={}", count(mt)))
            }
            _ => usage(),
        }
    }
}
