//! Records the commit the app was built from, for `WAVCRAFT_COMMIT` (`--version`, the About window,
//! the craft-log startup line and the `ABOUT` control answer), and embeds the Windows icon and
//! VERSIONINFO resource (`wavcraft.rc`) on Windows builds.
//!
//! Reads `.git` directly (HEAD, the ref it points at, `packed-refs`), because builds run in
//! containers and sandboxes without a `git` program. A worktree's `.git` file is followed to its
//! git directory; the refs live in the common directory. Anything missing reads as "unknown"; the
//! build never fails over it. The pattern is `crates/craft-log/build.rs`, with a 7-char hash.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn command_exists(name: &str) -> bool {
    Command::new(name).arg("--version").output().is_ok()
}

fn find_msvc_rc(arch: &str) -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    if command_exists("llvm-rc") {
        return Some(PathBuf::from("llvm-rc"));
    }
    let sdk_arch = match arch {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };
    for root_var in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Some(root) = env::var_os(root_var) else { continue };
        let bin_dir = PathBuf::from(root).join("Windows Kits").join("10").join("bin");
        let Ok(entries) = std::fs::read_dir(&bin_dir) else { continue };
        let mut versions: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.is_dir()).collect();
        versions.sort();
        for ver in versions.into_iter().rev() {
            let candidate = ver.join(sdk_arch).join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn compile_rc(compiler: &Path, args: &[&str], out: &Path) {
    let status = Command::new(compiler).args(args).status();
    if status.is_ok_and(|s| s.success()) {
        println!("cargo:rustc-link-arg-bin=wavcraft={}", out.display());
    } else {
        println!("cargo:warning=failed to compile wavcraft.rc with {}", compiler.display());
    }
}

/// The working tree's root for the repository holding `start`, its git directory, and the common
/// directory (they differ for a worktree: refs live in the common one, the index in its own).
fn git_dirs(start: &Path) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        let dot = d.join(".git");
        if dot.is_dir() {
            return Some((d.to_path_buf(), dot.clone(), dot));
        }
        if dot.is_file() {
            let text = std::fs::read_to_string(&dot).ok()?;
            let gitdir = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
            let gitdir = d.join(gitdir);
            let common = std::fs::read_to_string(gitdir.join("commondir")).ok().map(|c| gitdir.join(c.trim())).unwrap_or_else(|| gitdir.clone());
            return Some((d.to_path_buf(), gitdir, common));
        }
        dir = d.parent();
    }
    None
}

/// The current commit's short hash and the files worth watching for a change.
fn commit(manifest: &Path) -> (String, Vec<PathBuf>) {
    let Some((_, gitdir, common)) = git_dirs(manifest) else { return ("unknown".into(), Vec::new()) };
    let head_path = gitdir.join("HEAD");
    let mut watched = vec![head_path.clone()];
    let Ok(head) = std::fs::read_to_string(&head_path) else { return ("unknown".into(), watched) };
    let head = head.trim();
    let Some(refname) = head.strip_prefix("ref:").map(str::trim) else {
        return (short(head), watched);
    };
    let loose = common.join(refname);
    watched.push(loose.clone());
    watched.push(common.join("packed-refs"));
    if let Ok(sha) = std::fs::read_to_string(&loose) {
        return (short(sha.trim()), watched);
    }
    let packed = std::fs::read_to_string(common.join("packed-refs")).unwrap_or_default();
    let sha = packed.lines().find_map(|l| l.strip_suffix(refname).map(str::trim)).unwrap_or("unknown");
    (short(sha), watched)
}

fn short(sha: &str) -> String {
    if sha.len() >= 7 && sha.bytes().all(|b| b.is_ascii_hexdigit()) { sha[..7].to_owned() } else { "unknown".into() }
}

fn main() {
    let manifest = env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_default();
    let (commit, watched) = commit(&manifest);
    // A path that does not exist would make cargo rerun this at every build.
    for p in watched.iter().filter(|p| p.exists()) {
        println!("cargo:rerun-if-changed={}", p.display());
    }
    println!("cargo:rustc-env=WAVCRAFT_COMMIT={commit}");

    println!("cargo:rerun-if-changed=wavcraft.rc");
    println!("cargo:rerun-if-changed=../../assets/icon.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let Some(out_dir) = env::var_os("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    if target_env == "msvc" {
        let res = out_dir.join("wavcraft.res");
        let Some(rc) = find_msvc_rc(&target_arch) else {
            println!("cargo:warning=Windows resource compiler (rc.exe / llvm-rc) not found; skipping icon resource");
            return;
        };
        let res_str = res.to_string_lossy().into_owned();
        compile_rc(&rc, &["/nologo", "/fo", &res_str, "wavcraft.rc"], &res);
    } else {
        let obj = out_dir.join("wavcraft.res.o");
        let candidates =
            if target_arch == "aarch64" { ["aarch64-w64-mingw32-windres", "windres"] } else { ["x86_64-w64-mingw32-windres", "windres"] };
        let Some(windres) = candidates.iter().find(|cmd| command_exists(cmd)) else {
            println!("cargo:warning=windres not found; skipping icon resource");
            return;
        };
        let obj_str = obj.to_string_lossy().into_owned();
        compile_rc(Path::new(windres), &["-O", "coff", "-i", "wavcraft.rc", "-o", &obj_str], &obj);
    }
}
