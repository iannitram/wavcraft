//! Embeds the Windows icon and VERSIONINFO resource (`wavcraft.rc`) on Windows builds.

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

fn main() {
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
