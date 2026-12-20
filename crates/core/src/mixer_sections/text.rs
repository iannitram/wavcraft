use super::{MixerSection, MixerSections};

impl MixerSections {
    /// The text form: shown ids joined by commas, or "none".
    pub fn to_text(self) -> String {
        if self.shown == 0 {
            return "none".to_string();
        }
        self.shown().into_iter().map(MixerSection::id).collect::<Vec<_>>().join(",")
    }

    /// Read the text form (see the module comment). Any refusal is a message for the user.
    pub fn from_text(text: &str) -> Result<MixerSections, String> {
        let t = text.trim();
        if t.is_empty() {
            return Err("a section list is empty: write none to hide every section".to_string());
        }
        let mut out = MixerSections::none_shown();
        if t.eq_ignore_ascii_case("none") {
            return Ok(out);
        }
        for raw in t.split(',') {
            let tok = raw.trim();
            if tok.is_empty() {
                return Err("a section list has an empty item".to_string());
            }
            match MixerSection::from_id(tok) {
                Some(s) => out.set_shown(s, true),
                None => return Err(format!("unknown mixer section {tok:?}: use eq, effects, sends or io")),
            }
        }
        Ok(out)
    }
}
