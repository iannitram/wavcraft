//! Operating system, CPU, memory, session, and locale parsing tests for diagnostic reports.

use super::super::*;

#[test]
fn windows_fields_come_from_the_environment_and_ver() {
    let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| (*v).to_owned());
    assert_eq!(
        windows_processor(&env(&[("PROCESSOR_IDENTIFIER", "AMD64 Family 26 Model 112 Stepping 0, AuthenticAMD ")])),
        "AMD64 Family 26 Model 112 Stepping 0, AuthenticAMD"
    );
    assert_eq!(windows_processor(&env(&[])), "");
    assert_eq!(windows_version("\r\nMicrosoft Windows [Version 10.0.26100.4652]\r\n").as_deref(), Some("Windows 10.0.26100.4652"));
    assert_eq!(windows_version("Microsoft Windows [Versión 10.0.19045.5965]"), None, "a translated word: no version");
    assert_eq!(windows_version(""), None);
    assert_eq!(gib(64 << 30), "64.0 GiB");
}

#[cfg(windows)]
#[test]
fn a_report_on_windows_names_the_processor_and_the_version_line() {
    let app = crate::App { name: "app", version: "1.0.0", ours: "app", default_filter: "warn" };
    let r = Report::new(&app);
    assert_ne!(r.get("processor", "model"), Some(UNKNOWN), "PROCESSOR_IDENTIFIER is always set on Windows");
    assert!(r.get("system", "operating system").is_some_and(|v| v.starts_with("Windows")), "{:?}", r.get("system", "operating system"));
}

#[test]
fn os_release_names_steamos_with_its_build() {
    let steamos = "NAME=\"SteamOS\"\nPRETTY_NAME=\"SteamOS\"\nVERSION_ID=\"3.8\"\nBUILD_ID=\"20260930.1\"\nVARIANT_ID=steamdeck\nID=steamos\n";
    assert_eq!(os_name(steamos), "SteamOS 3.8 (build 20260930.1) [steamdeck]");
    assert_eq!(os_name("NAME=Fedora Linux\nVERSION_ID=41\n"), "Fedora Linux 41");
    assert_eq!(os_name("PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nVERSION_ID=\"24.04\"\n"), "Ubuntu 24.04.1 LTS");
    assert_eq!(os_name(""), "");
}

#[test]
fn cpuinfo_and_meminfo() {
    let cpu = "processor\t: 0\nvendor_id\t: AuthenticAMD\nmodel name\t: AMD RYZEN AI MAX+ 395 w/ Radeon 8060S\nprocessor\t: 1\nmodel name\t: AMD RYZEN AI MAX+ 395 w/ Radeon 8060S\n";
    assert_eq!(cpu_model(cpu), "AMD RYZEN AI MAX+ 395 w/ Radeon 8060S");
    assert_eq!(cpu_model("processor : 0\nHardware : BCM2835\n"), "BCM2835");
    let mem = "MemTotal:       65536000 kB\nMemFree:         1000 kB\nMemAvailable:   32768000 kB\n";
    assert_eq!(meminfo(mem), ("62.5 GiB".into(), "31.2 GiB".into()));
    assert_eq!(meminfo("nothing"), (String::new(), String::new()));
}

#[test]
fn session_and_locale_from_the_environment() {
    let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| (*v).to_owned());
    assert_eq!(session(&env(&[("XDG_SESSION_TYPE", "wayland"), ("XDG_CURRENT_DESKTOP", "KDE")])), "wayland, KDE");
    assert_eq!(session(&env(&[("XDG_SESSION_TYPE", "wayland"), ("SteamGamepadUI", "1")])), "SteamOS Game Mode (gamescope)");
    assert_eq!(session(&env(&[("XDG_CURRENT_DESKTOP", "gamescope")])), "SteamOS Game Mode (gamescope)");
    assert_eq!(session(&env(&[("DISPLAY", ":0")])), "x11");
    if !cfg!(windows) {
        assert_eq!(session(&env(&[])), "unknown");
    }
    assert_eq!(locale(&env(&[("LANG", "en_US.UTF-8")])), "en_US.UTF-8");
    assert_eq!(locale(&env(&[("LANG", "")])), "unknown");
}
