//! What scripts and MCP may ask of a window: the `UI` verb and other window-only lines are
//! refused, and no argument can smuggle a second line onto the control channel.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use wavcraft_automation::remote::Remote;
use wavcraft_automation::{Backend, Request, script};

#[test]
fn scripts_and_requests_refuse_the_ui_verb() {
    for line in ["UI state", "UI click File", "UI key Enter", "UI"] {
        assert!(Request::parse(line).is_err(), "{line}");
        assert!(script::parse(line).is_err(), "{line}");
    }
}

#[test]
fn a_line_break_in_an_argument_is_not_sent() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let seen = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut lines = BufReader::new(stream.try_clone().expect("clone")).lines().map_while(Result::ok);
        let _ = lines.next();
        let _ = writeln!(stream, "OK");
        lines.collect::<Vec<_>>()
    });
    let mut remote = Remote::connect(port, "token").expect("connect");
    for name in ["edit.delete\nUI click File", "edit.delete\rQUIT discard"] {
        assert!(remote.execute(&Request::Action(name.to_string())).is_err_and(|e| e.contains("line break")));
    }
    let effect = Request::Effect { name: "invert".to_string(), args: "a=1\nUI state".to_string() };
    assert!(remote.execute(&effect).is_err());
    drop(remote);
    assert_eq!(seen.join().expect("the stand-in ends"), Vec::<String>::new());
}
