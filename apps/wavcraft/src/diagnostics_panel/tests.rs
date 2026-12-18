use wavcraft_core::diagnostics::Tool;

use super::*;

#[test]
fn tools_and_rows_parse() {
    assert!(matches!(parse_tool("declip threshold_db=-1 min_run=4"), Ok(Tool::DeClip(p)) if p.min_run == 4));
    assert!(matches!(parse_tool("DECLICK sensitivity=70"), Ok(Tool::DeClick(p)) if p.sensitivity == 70.0));
    assert!(parse_tool("declip min_run=1").is_err());
    assert!(parse_tool("normalize").is_err());
    assert_eq!(parse_rows("all", 3), Ok(vec![0, 1, 2]));
    assert_eq!(parse_rows("2, 0,2", 3), Ok(vec![0, 2]));
    assert!(parse_rows("3", 3).is_err());
    assert!(parse_rows("x", 3).is_err());
}
