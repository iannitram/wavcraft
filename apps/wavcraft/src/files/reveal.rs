//! Platform command builders for revealing a file in the system file manager.

/// The program and arguments that show `path` in the system file manager: macOS `open -R`,
/// Windows `explorer /select,`, anywhere else `xdg-open` on the containing folder.
pub fn reveal_command(os: &str, path: &str) -> Option<(String, Vec<String>)> {
    if path.is_empty() {
        return None;
    }
    Some(match os {
        "macos" => ("open".to_string(), vec!["-R".to_string(), path.to_string()]),
        "windows" => ("explorer".to_string(), vec![format!("/select,{path}")]),
        _ => {
            let dir = std::path::Path::new(path)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map_or_else(|| ".".to_string(), |p| p.to_string_lossy().into_owned());
            ("xdg-open".to_string(), vec![dir])
        }
    })
}

/// The command for this system, as one line for the control channel.
pub fn reveal_text(path: &str) -> Option<String> {
    let (prog, args) = reveal_command(std::env::consts::OS, path)?;
    Some(std::iter::once(prog).chain(args).collect::<Vec<_>>().join(" "))
}
