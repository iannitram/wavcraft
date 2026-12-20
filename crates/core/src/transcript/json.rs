//! Strict JSON serialization and deserialization for [`Transcript`].

use std::io;

use serde_json::{Map, Value};

use super::types::{Transcript, VERSION, Word, bad};

impl Transcript {
    /// The JSON form: `{"version":1,"sample_rate":…,"words":[{"text":…,"start":…,"end":…},…]}`.
    pub fn to_json(&self) -> String {
        let words: Vec<Value> = self
            .words
            .iter()
            .map(|w| {
                let mut m = Map::new();
                m.insert("text".into(), Value::from(w.text.as_str()));
                m.insert("start".into(), Value::from(w.start));
                m.insert("end".into(), Value::from(w.end));
                Value::Object(m)
            })
            .collect();
        let mut m = Map::new();
        m.insert("version".into(), Value::from(self.version));
        m.insert("sample_rate".into(), Value::from(self.sample_rate));
        m.insert("words".into(), Value::Array(words));
        Value::Object(m).to_string()
    }

    /// Read the JSON form back. Anything [`Transcript::check`] refuses, or that is not that
    /// layout, is an `InvalidData` error.
    pub fn from_json(text: &str) -> io::Result<Transcript> {
        let v: Value = serde_json::from_str(text).map_err(|e| bad(format!("not JSON ({e})")))?;
        let obj = v.as_object().ok_or_else(|| bad("not an object"))?;
        let version = u32_field(obj, "version")?;
        if version != VERSION {
            return Err(bad(format!("version {version} (this build reads {VERSION})")));
        }
        let sample_rate = u32_field(obj, "sample_rate")?;
        let list = obj.get("words").and_then(Value::as_array).ok_or_else(|| bad("no word list"))?;
        let mut words = Vec::new();
        words.try_reserve_exact(list.len()).map_err(|_| io::Error::new(io::ErrorKind::OutOfMemory, "transcript: too many words"))?;
        for (i, w) in list.iter().enumerate() {
            let w = w.as_object().ok_or_else(|| bad(format!("word {i} is not an object")))?;
            let text = w.get("text").and_then(Value::as_str).ok_or_else(|| bad(format!("word {i} has no text")))?;
            let frame = |key: &str| w.get(key).and_then(Value::as_u64).ok_or_else(|| bad(format!("word {i} has no whole-frame {key}")));
            words.push(Word { text: text.to_string(), start: frame("start")?, end: frame("end")? });
        }
        let t = Transcript { version, sample_rate, words };
        t.check()?;
        Ok(t)
    }
}

/// Extract a required whole-number `u32` field from a JSON object.
fn u32_field(obj: &Map<String, Value>, key: &str) -> io::Result<u32> {
    let n = obj.get(key).and_then(Value::as_u64).ok_or_else(|| bad(format!("no whole-number {key}")))?;
    u32::try_from(n).map_err(|_| bad(format!("{key} {n} is too large")))
}
