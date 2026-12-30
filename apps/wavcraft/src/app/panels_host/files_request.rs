//! Control-channel handler for `FILES …` commands.

use crate::app::*;

impl WaveApp {
    /// `FILES …` from the control channel.
    pub(in crate::app) fn files_request(&mut self, rest: &str) -> String {
        let mut words = rest.split_whitespace();
        match words.next().map(str::to_ascii_lowercase).as_deref() {
            None => self.files_listing(),
            Some("sort") => {
                let (col, dir) = (words.next(), words.next().map(str::to_ascii_lowercase));
                match (col.map(str::to_ascii_lowercase).as_deref(), col.and_then(files::Col::parse), dir.as_deref()) {
                    (Some("none"), _, None) => self.files.sort = None,
                    (_, Some(c), Some("asc")) => self.files.sort = Some((c, true)),
                    (_, Some(c), Some("desc")) => self.files.sort = Some((c, false)),
                    _ => {
                        return "ERR FILES sort <name|unsaved|duration|rate|channels|bits|format|path|title|size> asc|desc, or FILES sort none"
                            .to_string();
                    }
                }
                format!("OK sort={}", self.files.sort_text())
            }
            Some("filter") => {
                let text = rest.trim().get("filter".len()..).unwrap_or("").trim();
                self.files.filter = text.to_string();
                format!("OK filter={text:?}")
            }
            Some("columns") => {
                let list = rest.trim().get("columns".len()..).unwrap_or("").trim();
                if !list.is_empty() {
                    match files::parse_columns(list) {
                        Ok(cols) => self.set_columns(cols),
                        Err(e) => return format!("ERR {e}"),
                    }
                }
                format!("OK columns={}", files::columns_text(&self.files.columns))
            }
            // Making an imported row current starts opening its file: poll STATE until busy=0.
            Some("select") if words.clone().next().is_some_and(|w| w.contains('.')) => {
                let w = words.next().unwrap_or_default();
                let (row, ch) = w.split_once('.').unwrap_or_default();
                match (row.parse::<usize>(), ch.parse::<usize>()) {
                    (Ok(i), Ok(ch)) => match self.file_row_doc(i).and_then(|d| self.select_channel(d, ch)) {
                        Ok(()) => format!("OK current={} channel={ch}", self.docs.current()),
                        Err(e) => format!("ERR {e}"),
                    },
                    _ => "ERR FILES select <row>.<channel>, channels counted from 0".to_string(),
                }
            }
            Some("select") => match words.next().and_then(|w| w.parse::<usize>().ok()) {
                Some(i) => match self.file_row_doc(i).and_then(|d| self.activate_row(d)) {
                    Ok(Some(d)) => format!("OK current={d}"),
                    Ok(None) => "OK opening".to_string(),
                    Err(e) => format!("ERR {e}"),
                },
                None => "ERR FILES select <row>, from FILES".to_string(),
            },
            Some(verb @ ("expand" | "collapse")) => match words.next().and_then(|w| w.parse::<usize>().ok()) {
                Some(i) => {
                    let rows = self.file_rows();
                    let shown = self.files.arrange(&rows);
                    match shown.get(i) {
                        Some(r) => {
                            let r = (*r).clone();
                            match self.files.set_expanded(&r, verb == "expand") {
                                Ok(()) => format!("OK expanded={}", u8::from(self.files.is_expanded(&r))),
                                Err(e) => format!("ERR {e}"),
                            }
                        }
                        None => format!("ERR no row {i} (the table shows {} rows)", shown.len()),
                    }
                }
                None => format!("ERR FILES {verb} <row>, from FILES"),
            },
            // What Reveal would run for row <i> (the current document without one). It is not run from here.
            Some("reveal") => {
                let doc = match words.next() {
                    Some(w) => w.parse::<usize>().map_err(|_| "FILES reveal [row]".to_string()).and_then(|i| self.file_row_doc(i)),
                    None => Ok(self.docs.current()),
                };
                match doc.map(|d| self.file_rows().into_iter().find(|r| r.doc == d).map(|r| r.path).unwrap_or_default()) {
                    Ok(path) => {
                        files::reveal_text(&path).map_or_else(|| "ERR this document has no file yet".to_string(), |c| format!("OK would run: {c}"))
                    }
                    Err(e) => format!("ERR {e}"),
                }
            }
            _ => "ERR FILES [sort <col> asc|desc | filter <text> | columns [<list>] | select <row>[.<channel>] | expand <row> | collapse <row> | reveal [row]]".to_string(),
        }
    }
}
