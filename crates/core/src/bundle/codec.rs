use std::collections::BTreeMap;

use crate::settings::Settings;

use super::format::{Bundle, MAGIC, MAX_BUNDLE_BYTES, MAX_FILES, SETTINGS_FILE, is_bundle_name};

impl Bundle {
    /// The bundle's text.
    pub fn to_text(&self) -> String {
        let mut out = format!("{MAGIC}\n");
        for (name, text) in &self.files {
            out.push_str(&format!("file {name} {}\n{text}\n", text.len()));
        }
        out.push_str("end\n");
        out
    }

    /// Read and check a bundle. The error says what is wrong, in words.
    pub fn parse(text: &str) -> Result<Bundle, String> {
        if text.len() > MAX_BUNDLE_BYTES {
            return Err(format!("the file is larger than {} MiB, so it is not a settings file", MAX_BUNDLE_BYTES / 1024 / 1024));
        }
        let mut rest = text;
        let take_line = |rest: &mut &str| -> Option<String> {
            let (line, tail) = rest.split_once('\n')?;
            *rest = tail;
            Some(line.trim_end_matches('\r').to_string())
        };
        if take_line(&mut rest).as_deref() != Some(MAGIC) {
            return Err(format!("this is not a WavCraft settings file (its first line should be \"{MAGIC}\")"));
        }
        let mut files = BTreeMap::new();
        loop {
            let Some(line) = take_line(&mut rest) else { return Err("the file ends early (no \"end\" line); it may be cut short".into()) };
            if line == "end" {
                break;
            }
            let Some((name, len)) = line.strip_prefix("file ").and_then(|spec| spec.rsplit_once(' ')) else {
                return Err(format!("unexpected line {line:?}"));
            };
            let len: usize = len.parse().map_err(|_| format!("bad length in {line:?}"))?;
            if !is_bundle_name(name) {
                return Err(format!("{name:?} is not a settings file WavCraft keeps"));
            }
            if files.len() >= MAX_FILES {
                return Err(format!("more than {MAX_FILES} files"));
            }
            if len > rest.len() || !rest.is_char_boundary(len) {
                return Err(format!("{name} is cut short or damaged"));
            }
            let (body, tail) = rest.split_at(len);
            let Some(tail) = tail.strip_prefix('\n') else { return Err(format!("{name} is damaged (its length does not match)")) };
            rest = tail;
            if body.contains('\0') {
                return Err(format!("{name} is not text"));
            }
            if files.insert(name.to_string(), body.to_string()).is_some() {
                return Err(format!("{name} appears twice"));
            }
        }
        let Some(settings) = files.get(SETTINGS_FILE) else { return Err("there is no settings.txt in it".into()) };
        Settings::validate(settings).map_err(|e| format!("settings.txt: {e}"))?;
        Ok(Bundle { files })
    }
}
