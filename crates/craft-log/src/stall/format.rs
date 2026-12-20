use std::fmt::Write as _;
use std::time::Duration;

pub(super) fn secs(d: Duration) -> String {
    format!("{:.1} s", d.as_secs_f64())
}

pub(super) fn numbers_text(numbers: &[(&'static str, f64)]) -> String {
    if numbers.is_empty() {
        return String::new();
    }
    let mut s = String::from(" [");
    for (i, (k, v)) in numbers.iter().enumerate() {
        let _ = write!(s, "{}{k}={v}", if i == 0 { "" } else { " " });
    }
    s.push(']');
    s
}
