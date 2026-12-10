//! S5.2 (#1695): the `wavcraft.com` console companion, the code half of N2.5.
//!
//! On Windows the release `wavcraft.exe` is a windowed program, so its `convert`, `inspect`, `run`
//! and `mcp` subcommands cannot reach a terminal with intact standard pipes and exit codes. This
//! tiny console-subsystem program is built beside it (`target/release/wavcraft_com.exe`, shipped
//! as `wavcraft.com`): it runs the `wavcraft.exe` in its own folder with the same arguments and
//! the inherited standard handles, and exits with that program's exit code. It forwards only; it
//! reimplements no subcommand, opens no file, and attaches to no console of its own.
//!
//! With no `wavcraft.exe` beside it, it exits 2 with a message naming the missing program on
//! standard error and prints nothing on standard output.
//!
//! **Platform:** Windows. The bin builds on every system so the package does, but only Windows
//! ships it beside `wavcraft.exe`.

use std::io::Write;
use std::process::Command;

/// The exit code for every failure of the companion itself. The windowed program's own exit code
/// is passed through whenever it runs.
const FAILED: i32 = 2;

fn main() {
    std::process::exit(run());
}

/// The program this companion forwards to: `wavcraft.exe` on Windows, the plain `wavcraft`
/// elsewhere.
fn target_name() -> &'static str {
    if cfg!(windows) { "wavcraft.exe" } else { "wavcraft" }
}

/// Run the program beside this one with this program's arguments and standard handles, and answer
/// with its exit code. Failing to find it or to run it is one line on standard error and
/// [`FAILED`]; standard output stays empty.
fn run() -> i32 {
    let Ok(exe) = std::env::current_exe() else {
        return fail("cannot find this program's own path");
    };
    let Some(dir) = exe.parent() else {
        return fail("cannot find the folder this program runs from");
    };
    let target = dir.join(target_name());
    if !target.is_file() {
        return fail(&format!("no {} beside this program in {}", target_name(), dir.display()));
    }
    match Command::new(&target).args(std::env::args_os().skip(1)).status() {
        Ok(status) => status.code().unwrap_or(FAILED),
        Err(e) => fail(&format!("cannot run {}: {e}", target.display())),
    }
}

/// One line naming the problem on standard error, then [`FAILED`].
fn fail(reason: &str) -> i32 {
    let _ = writeln!(std::io::stderr(), "wavcraft: {reason}");
    FAILED
}
