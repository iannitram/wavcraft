//! RFC 4180 CSV serialization and parsing for [`MarkerRow`] lists.

use super::super::{MtError, err};
use super::{MarkerRow, check_row};

/// The header line, without its line end.
const HEADER: &str = "name,start_s,end_s";

/// The rows as CSV text: the header, then one CRLF-ended line per row, in the order given.
pub fn markers_csv(rows: &[MarkerRow]) -> String {
    let mut out = String::from(HEADER);
    out.push_str("\r\n");
    for row in rows {
        out.push_str(&quote(&row.name));
        out.push(',');
        out.push_str(&row.start_s.to_string());
        out.push(',');
        if let Some(end) = row.end_s {
            out.push_str(&end.to_string());
        }
        out.push_str("\r\n");
    }
    out
}

/// The name as one CSV field: quoted only when it holds a comma, a quote or a line break.
fn quote(name: &str) -> String {
    if name.contains([',', '"', '\n', '\r']) { format!("\"{}\"", name.replace('"', "\"\"")) } else { name.to_string() }
}

/// Rows from CSV text (CRLF or LF line ends, blank lines skipped, a missing final line end
/// allowed). Every error names the line (1-based) where the row starts.
pub fn parse_markers_csv(text: &str) -> Result<Vec<MarkerRow>, MtError> {
    let mut records = split_records(text)?.into_iter();
    match records.next() {
        None => return err("the text has no header line"),
        Some((line, fields)) => {
            if fields.join(",") != HEADER {
                return err(format!("line {line}: expected the header {HEADER}"));
            }
        }
    }
    let mut rows = Vec::new();
    for (line, fields) in records {
        if fields.len() == 1 && fields[0].trim().is_empty() {
            continue;
        }
        if fields.len() != 3 {
            return err(format!("line {line}: expected 3 fields, found {}", fields.len()));
        }
        let Some(start_s) = parse_seconds(&fields[1]) else {
            return err(format!("line {line}: start_s is not a number of seconds, 0 or more"));
        };
        let end_s = if fields[2].trim().is_empty() {
            None
        } else {
            let Some(end) = parse_seconds(&fields[2]) else {
                return err(format!("line {line}: end_s is not a number of seconds, 0 or more"));
            };
            Some(end)
        };
        let row = MarkerRow { name: fields[0].clone(), start_s, end_s };
        if let Err(why) = check_row(&row) {
            return err(format!("line {line}: {why}"));
        }
        rows.push(row);
    }
    Ok(rows)
}

fn parse_seconds(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok()
}

/// Split CSV text into records of fields, each with the line where it starts. A quoted field
/// may hold commas, doubled quotes and line breaks. A `\r` outside quotes is dropped.
fn split_records(text: &str) -> Result<Vec<(usize, Vec<String>)>, MtError> {
    let mut records: Vec<(usize, Vec<String>)> = Vec::new();
    let mut fields: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut line = 1usize;
    let mut record_line = 1usize;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                if c == '\n' {
                    line += 1;
                }
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            in_quotes = true;
        } else if c == ',' {
            fields.push(std::mem::take(&mut field));
        } else if c == '\n' {
            fields.push(std::mem::take(&mut field));
            records.push((record_line, std::mem::take(&mut fields)));
            line += 1;
            record_line = line;
        } else if c != '\r' {
            field.push(c);
        }
    }
    if in_quotes {
        return err(format!("line {record_line}: a quoted name is never closed"));
    }
    if !field.is_empty() || !fields.is_empty() {
        fields.push(field);
        records.push((record_line, fields));
    }
    Ok(records)
}
