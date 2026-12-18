//! Redacting secret arguments, URL passwords, and environment secret values from CLI logs.

use std::path::Path;

/// What a secret argument's value shows as.
pub const HIDDEN: &str = "***";

pub(super) fn hide<'a>(text: &'a str, secrets: &[String]) -> std::borrow::Cow<'a, str> {
    let mut out = std::borrow::Cow::Borrowed(text);
    for s in secrets {
        if out.contains(s.as_str()) {
            out = std::borrow::Cow::Owned(out.replace(s.as_str(), HIDDEN));
        }
    }
    out
}

/// `args` as logged, and the secret values found: the value after an argument named in
/// `secret_args` (`--token <value>`), or after its `=` (`--token=<value>`), shows as [`HIDDEN`].
/// The caller reads the arguments with `args_os` and converts them lossily (`args` panics on an
/// argument that is not Unicode, a Latin-1 file name on Linux, turning a usage error into a
/// crash); the program's own handling of its arguments is not touched.
pub fn mask_args(args: &[String], secret_args: &[&str]) -> (Vec<String>, Vec<String>) {
    mask_args_checked(args, secret_args, &|_| false, &[])
}

/// [`mask_args`], also hiding: an argument (or a `--flag=` value) that `looks_secret` says is
/// one, wherever it stands; a URL's password (`scheme://user:password@`, or its whole user part
/// when it has no password, `https://<token>@host`); and every one of `env_secrets` (the values of
/// secret environment switches) wherever it appears. The secrets found come back with `env_secrets`.
pub fn mask_args_checked(
    args: &[String],
    secret_args: &[&str],
    looks_secret: &dyn Fn(&str) -> bool,
    env_secrets: &[String],
) -> (Vec<String>, Vec<String>) {
    let mut shown = Vec::with_capacity(args.len());
    let mut secrets: Vec<String> = env_secrets.to_vec();
    let mut hide_next = false;
    for a in args {
        // the value after a secret flag is hidden, unless it is itself a secret flag
        // (`--token --token s3cr3t`, `--token --token=s3cr3t`): then it is read as one, so the
        // value after it is hidden too
        let is_secret_flag = secret_args.contains(&a.as_str()) || a.split_once('=').is_some_and(|(f, _)| secret_args.contains(&f));
        if std::mem::take(&mut hide_next) && !is_secret_flag {
            secrets.push(a.clone());
            shown.push(HIDDEN.to_owned());
            continue;
        }
        if secret_args.contains(&a.as_str()) {
            hide_next = true;
            shown.push(a.clone());
        } else if let Some((flag, value)) = a.split_once('=').filter(|(f, v)| secret_args.contains(f) || (f.starts_with('-') && looks_secret(v))) {
            secrets.push(value.to_owned());
            shown.push(format!("{flag}={HIDDEN}"));
        } else if looks_secret(a) {
            secrets.push(a.clone());
            shown.push(HIDDEN.to_owned());
        } else {
            secrets.extend(url_secret(a));
            shown.push(a.clone());
        }
    }
    secrets.retain(|s| !s.is_empty());
    secrets.dedup();
    (shown, secrets)
}

/// The secret part of the first URL in `arg` with a user part: its password
/// (`https://sam:hunter2@host` gives `hunter2`), or the whole user part when it has none
/// (`https://ghp_abc@host`, a token used as the user name).
fn url_secret(arg: &str) -> Option<String> {
    let rest = &arg[arg.find("://")? + 3..];
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let user = &authority[..authority.rfind('@')?];
    let secret = user.split_once(':').map_or(user, |(_, password)| password);
    (!secret.is_empty()).then(|| secret.to_owned())
}

/// The shortest environment value [`env_secret_values`] hides: a shorter one would rewrite
/// ordinary words in every line.
pub const MIN_ENV_SECRET: usize = 8;

/// The values of the environment's secret switches (named by [`crate::report::is_secret_name`],
/// whatever their prefix), so that one also passed as an argument, or echoed in an error, is hidden
/// in the log. Left alone: values shorter than [`MIN_ENV_SECRET`], and absolute paths
/// (`SSH_AUTH_SOCK=/run/…` names a socket, not a secret).
pub fn env_secret_values(vars: &[(String, String)]) -> Vec<String> {
    vars.iter()
        .filter(|(k, v)| crate::report::is_secret_name(k) && v.chars().count() >= MIN_ENV_SECRET && !Path::new(v).is_absolute())
        .map(|(_, v)| v.clone())
        .collect()
}
