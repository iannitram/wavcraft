//! Home-folder masking, switch filtering, and secret-name detection tests for diagnostic reports.

use super::super::*;

#[test]
fn masking_replaces_the_home_folder_only_where_a_path_continues() {
    let home = Some("/home/deck");
    assert_eq!(mask_with("/home/deck/dev/x and /home/deck", home), "~/dev/x and ~");
    assert_eq!(mask_with("/home/deckard/x", home), "/home/deckard/x");
    assert_eq!(mask_with("FILMCRAFT_DATA_DIR=/home/deck/a:/home/deck/b", home), "FILMCRAFT_DATA_DIR=~/a:~/b");
    assert_eq!(mask_with("C:\\Users\\sam\\AppData", Some("C:\\Users\\sam\\")), "~\\AppData");
    assert_eq!(mask_with("/x", None), "/x");
    assert_eq!(mask_with("/x", Some("/")), "/x", "a root home masks nothing");
}

#[test]
fn the_home_folder_is_masked_before_any_character_that_cannot_continue_its_name() {
    let home = Some("/home/deck");
    for (text, want) in [
        ("see /home/deck.", "see ~."),
        ("[/home/deck]", "[~]"),
        ("<path>/home/deck</path>", "<path>~</path>"),
        ("a=/home/deck&b=1", "a=~&b=1"),
        ("/home/deck\nnext", "~\nnext"),
        ("/home/deck\tx", "~\tx"),
        ("{\"dir\":\"/home/deck\"}", "{\"dir\":\"~\"}"),
        ("/home/deck|/home/deck=", "~|~="),
    ] {
        assert_eq!(mask_with(text, home), want, "{text:?}");
    }
    // another user's folder whose name starts the same is not this home
    assert_eq!(mask_with("/home/deck_2/x /home/deck-old /home/deck9", home), "/home/deck_2/x /home/deck-old /home/deck9");
}

#[test]
fn switches_are_ours_and_sorted() {
    let vars: Vec<(String, String)> =
        [("PATH", "/bin"), ("FILMCRAFT_DATA_DIR", "/d"), ("CRAFT_LOG", "debug"), ("RUST_LOG", "info"), ("WGPU_BACKEND", "vulkan")]
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect();
    let got: Vec<String> = switches(&vars, &["FILMCRAFT_", "WGPU_"], &[]).into_iter().map(|(k, v)| format!("{k}={v}")).collect();
    assert_eq!(got, ["CRAFT_LOG=debug", "FILMCRAFT_DATA_DIR=/d", "RUST_LOG=info", "WGPU_BACKEND=vulkan"]);
}

#[test]
fn a_secret_switch_shows_only_that_it_is_set() {
    let vars: Vec<(String, String)> = [("APP_CONTROL_TOKEN", "s3cr3t-value"), ("APP_DATA_DIR", "/d"), ("APP_REMOTE", "hunter2")]
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect();
    let got: Vec<String> = switches(&vars, &["APP_"], &["APP_REMOTE"]).into_iter().map(|(k, v)| format!("{k}={v}")).collect();
    assert!(!got.iter().any(|l| l.contains("s3cr3t-value") || l.contains("hunter2")), "{got:?}");
    // named in the list, or by its name
    assert_eq!(got, ["APP_CONTROL_TOKEN=set (***)", "APP_DATA_DIR=/d", "APP_REMOTE=set (***)"]);
}

#[test]
fn secret_names_beyond_token_and_password_are_caught() {
    for name in ["APP_APIKEY", "APP_SIGNING_KEY", "APP_DB_PASS", "APP_SMTP_PWD", "APP_BEARER", "APP_COOKIE", "APP_PRIVATE_KEY_PEM"] {
        assert!(is_secret_name(name), "{name}");
    }
    for name in ["APP_DATA_DIR", "APP_KEYFRAMES", "APP_BYPASS_CACHE", "APP_PASSES", "WGPU_BACKEND"] {
        assert!(!is_secret_name(name), "{name}");
    }
}

#[test]
fn the_home_folder_comes_from_the_platforms_own_variables() {
    let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| (*v).to_owned());
    // Windows does not set HOME: USERPROFILE, HOMEDRIVE + HOMEPATH, in both slash styles
    let win = env(&[("USERPROFILE", "C:\\Users\\sam"), ("HOMEDRIVE", "D:"), ("HOMEPATH", "\\Users\\sam")]);
    let homes = home_folders(&win, true);
    assert_eq!(homes, ["C:\\Users\\sam", "C:/Users/sam", "D:\\Users\\sam", "D:/Users/sam"]);
    assert_eq!(
        mask_homes("C:\\Users\\sam\\AppData c:\\users\\SAM\\x C:/Users/sam/y D:\\Users\\sam. C:\\Users\\sama", &homes, true),
        "~\\AppData ~\\x ~/y ~. C:\\Users\\sama"
    );
    // Git Bash's HOME is masked too
    assert!(home_folders(&env(&[("USERPROFILE", "C:\\Users\\sam"), ("HOME", "/c/Users/sam")]), true).contains(&"/c/Users/sam".to_owned()));
    // Unix: HOME only
    assert_eq!(home_folders(&env(&[("HOME", "/home/deck/"), ("USERPROFILE", "x:\\y")]), false), ["/home/deck"]);
    assert!(home_folders(&env(&[("HOME", "/")]), false).is_empty());
}
