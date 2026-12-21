//! Unit tests for `craft_log::line` timestamp formatting, escaping, and line truncation.

use super::*;
use std::time::{Duration, UNIX_EPOCH};

#[test]
fn timestamps_are_utc_with_milliseconds() {
    assert_eq!(timestamp(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
    // 2026-10-13 17:47:32.123 UTC
    assert_eq!(timestamp(UNIX_EPOCH + Duration::from_millis(1_791_913_652_123)), "2026-10-13T17:47:32.123Z");
    assert_eq!(timestamp(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29T00:00:00.000Z");
}

#[test]
fn text_and_json_lines() {
    let l = Line { ts: "T", level: log::Level::Warn, pid: Some(42), thread: "main", target: "a::b", message: "say \"hi\"\n" };
    assert_eq!(l.text(), "T WARN  [42 main] a::b: say \"hi\"\n");
    assert_eq!(l.json(), "{\"ts\":\"T\",\"level\":\"WARN\",\"pid\":42,\"thread\":\"main\",\"target\":\"a::b\",\"msg\":\"say \\\"hi\\\"\"}\n");
    let l = Line { pid: None, message: "tab\there\u{1}", ..l };
    assert!(l.json().contains("\"msg\":\"tab\\there\\u0001\""));
}

#[test]
fn control_characters_cannot_forge_a_line() {
    let forged = "open x\n2026-10-13T00:00:00.000Z ERROR [1 main] app: forged\r\u{1}\u{7f}\u{85}\u{2028}tab\tkept";
    let l = Line { ts: "T", level: log::Level::Warn, pid: Some(42), thread: "main", target: "app", message: forged };
    let text = l.text();
    assert_eq!(text.matches('\n').count(), 1, "one record, one line: {text:?}");
    assert_eq!(text, "T WARN  [42 main] app: open x\\n2026-10-13T00:00:00.000Z ERROR [1 main] app: forged\\r\\u{1}\\u{7f}\\u{85}\\u{2028}tab\tkept\n");
    let l = Line { thread: "a\nb", target: "t\n", message: "m", ..l };
    assert_eq!(l.text(), "T WARN  [42 a\\nb] t\\n: m\n");
}

#[test]
fn a_long_message_is_cut_with_a_count() {
    const CUT: usize = 8 * 1024; // MAX_MESSAGE_BYTES
    let long = format!("{}é{}", "a".repeat(CUT - 1), "b".repeat(2000));
    let l = Line { ts: "T", level: log::Level::Info, pid: None, thread: "main", target: "app", message: &long };
    let text = l.text();
    let kept = text.strip_prefix("T INFO  [main] app: ").and_then(|t| t.strip_suffix("…(2002 bytes cut)\n"));
    assert!(kept.is_some_and(|k| k.len() == CUT - 1 && k.bytes().all(|b| b == b'a')), "{} bytes: …{:?}", text.len(), &text[text.len() - 40..]);
    assert!(l.json().ends_with("…(2002 bytes cut)\"}\n"));
    let short = Line { message: "short", ..l };
    assert_eq!(short.text(), "T INFO  [main] app: short\n");
}
