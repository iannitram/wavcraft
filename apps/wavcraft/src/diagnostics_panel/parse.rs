use std::collections::BTreeSet;

use wavcraft_core::diagnostics::{Tool, declick, declip};

/// `declip|declick [key=value...]` as the tool with those settings.
pub fn parse_tool(args: &str) -> Result<Tool, String> {
    let (name, rest) = args.trim().split_once(' ').unwrap_or((args.trim(), ""));
    match name.to_ascii_lowercase().as_str() {
        "declip" => {
            let v = declip::Params::parse(rest)?;
            Ok(Tool::DeClip(declip::Params { threshold_db: v[0], min_run: v[1] as u32 }))
        }
        "declick" => {
            let v = declick::Params::parse(rest)?;
            Ok(Tool::DeClick(declick::Params::from_list(&v)))
        }
        _ => Err(format!("{name:?}: write declip or declick")),
    }
}

/// `all` or `i,j,k` as row indices below `count`.
pub fn parse_rows(args: &str, count: usize) -> Result<Vec<usize>, String> {
    let args = args.trim();
    if args.eq_ignore_ascii_case("all") {
        return Ok((0..count).collect());
    }
    let mut rows = BTreeSet::new();
    for word in args.split(',') {
        let i: usize = word.trim().parse().map_err(|_| format!("{word:?} is not a row number"))?;
        if i >= count {
            return Err(format!("row {i} is not in the list of {count}"));
        }
        rows.insert(i);
    }
    Ok(rows.into_iter().collect())
}
