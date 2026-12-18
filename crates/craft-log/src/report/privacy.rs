//! Home-folder masking and environment switch redaction.

/// `~` in place of this machine's home folder ([`home_folders`]), wherever it is a whole path or
/// starts one in `text`. On Windows the match ignores ASCII case, as its file names do.
pub fn mask_home(text: &str) -> String {
    let homes = home_folders(&|k| std::env::var(k).ok(), cfg!(windows));
    mask_homes(text, &homes, cfg!(windows))
}

/// The home folders to mask, longest first: on Unix `HOME`; on Windows `USERPROFILE`,
/// `HOMEDRIVE` + `HOMEPATH`, and `HOME` when set (Git Bash and MSYS set it), each also written with
/// forward slashes. `env` reads a variable (tests pass their own).
pub fn home_folders(env: &dyn Fn(&str) -> Option<String>, windows: bool) -> Vec<String> {
    let mut homes: Vec<String> = Vec::new();
    let mut add = |h: Option<String>| {
        if let Some(h) = h.map(|h| h.trim_end_matches(['/', '\\']).to_owned()).filter(|h| h.len() > 1) {
            let forward = h.replace('\\', "/");
            homes.push(h);
            if windows {
                homes.push(forward);
            }
        }
    };
    if windows {
        add(env("USERPROFILE"));
        add(env("HOMEDRIVE").zip(env("HOMEPATH")).map(|(d, p)| format!("{d}{p}")));
    }
    add(env("HOME"));
    homes.sort_by_key(|h| std::cmp::Reverse(h.len()));
    homes.dedup();
    homes
}

/// [`mask_home`] with the home folder given (case as given).
pub fn mask_with(text: &str, home: Option<&str>) -> String {
    let homes: Vec<String> = home.map(|h| h.trim_end_matches(['/', '\\']).to_owned()).into_iter().collect();
    mask_homes(text, &homes, false)
}

/// Each occurrence of one of `homes` (tried in order) that is not followed by a character that
/// could continue a folder name (a letter, a digit, `_` or `-`) becomes `~`: `/home/deck/x`,
/// `/home/deck.`, `[/home/deck]`, `/home/deck&` and a home at the end of a line are masked;
/// `/home/deckard` is left alone when the home folder is `/home/deck`. A home of one character
/// (`/`) masks nothing.
pub fn mask_homes(text: &str, homes: &[String], ignore_ascii_case: bool) -> String {
    let mut out = text.to_owned();
    for home in homes.iter().filter(|h| h.len() > 1) {
        out = mask_one(&out, home, ignore_ascii_case);
    }
    out
}

fn mask_one(text: &str, home: &str, ignore_ascii_case: bool) -> String {
    // ASCII lower-casing keeps every byte offset, so positions found in the copy hold in `text`
    let (hay, needle) = if ignore_ascii_case { (text.to_ascii_lowercase(), home.to_ascii_lowercase()) } else { (text.to_owned(), home.to_owned()) };
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(i) = hay[at..].find(&needle).map(|i| at + i) {
        let end = i + needle.len();
        let continues = text[end..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-');
        out.push_str(&text[at..i]);
        out.push_str(if continues { &text[i..end] } else { "~" });
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

/// What a secret switch shows in place of its value.
pub const SECRET_SET: &str = "set (***)";

/// Whether a switch's name says it holds a secret (`…TOKEN…`, `…SECRET…`, `…PASSWORD…`,
/// `…PASSWD…`, `…CREDENTIAL…`, `…API_KEY…`, `…APIKEY…`, `…AUTH…`, `…BEARER…`, `…COOKIE…`,
/// `…PRIVATE_KEY…`, or ending `_KEY`, `_PASS`, `_PWD`), a guard for switches nobody listed.
pub fn is_secret_name(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    ["TOKEN", "SECRET", "PASSWORD", "PASSWD", "CREDENTIAL", "API_KEY", "APIKEY", "AUTH", "BEARER", "COOKIE", "PRIVATE_KEY"]
        .iter()
        .any(|w| n.contains(w))
        || ["_KEY", "_PASS", "_PWD"].iter().any(|w| n.ends_with(w))
}

/// The switches among `vars`: `CRAFT_*`, `RUST_LOG`, and names starting with one of `prefixes`,
/// sorted by name; those named in `secret` or by [`is_secret_name`] show [`SECRET_SET`].
pub fn switches(vars: &[(String, String)], prefixes: &[&str], secret: &[&str]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vars
        .iter()
        .filter(|(k, _)| k.starts_with("CRAFT_") || k == "RUST_LOG" || prefixes.iter().any(|p| k.starts_with(p)))
        .map(|(k, v)| if secret.contains(&k.as_str()) || is_secret_name(k) { (k.clone(), SECRET_SET.to_owned()) } else { (k.clone(), v.clone()) })
        .collect();
    out.sort();
    out
}
