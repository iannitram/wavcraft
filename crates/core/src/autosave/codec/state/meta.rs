//! A source's [`Metadata`] as a journal record (JSON; bytes as hex).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::doc::{DocState, SourceFormat};
use crate::meta::{Bext, InfoTags, Metadata};
use crate::xmp::Xmp;

/// A record longer than this is not parsed (the parts of a WAV it holds are far smaller).
const MAX_BYTES: usize = 32 << 20;

/// The record for `now`, unless its metadata is that of the step before (none: the default).
pub(super) fn changed(before: Option<&Arc<SourceFormat>>, now: &Arc<SourceFormat>) -> Option<String> {
    let same = match before {
        Some(b) => Arc::ptr_eq(b, now) || b.meta == now.meta,
        None => now.meta == Metadata::default(),
    };
    (!same).then(|| encode(&now.meta))
}

/// `b` as lower-case hex, two digits a byte.
fn hex(b: &[u8]) -> String {
    b.iter().fold(String::with_capacity(b.len() * 2), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

/// The bytes of a hex string, or `None` when it is not one.
fn unhex(v: &Value) -> Option<Vec<u8>> {
    let t = v.as_str()?.as_bytes();
    if !t.len().is_multiple_of(2) {
        return None;
    }
    t.chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect()
}

/// The string `v` holds, or `None` when it is not a string.
fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

/// The JSON of `m`, which [`decode`] reads back.
fn encode(m: &Metadata) -> String {
    let bext = m.bext.as_ref().map(|b| {
        json!([
            b.description,
            b.originator,
            b.originator_reference,
            b.origination_date,
            b.origination_time,
            b.time_reference,
            hex(&b.tail),
            b.coding_history
        ])
    });
    let info: Vec<Value> = m.info.0.iter().map(|(id, v)| json!([hex(id), hex(v)])).collect();
    json!({
        "bext": bext, "info": info, "info_edited": m.info_edited, "ixml": m.ixml.as_deref().map(hex),
        "chnames": m.chnames, "chnames_edited": m.chnames_edited, "xmp": m.xmp.as_ref().map(Xmp::text),
        "xmp_problem": m.xmp_problem, "xmp_edited": m.xmp_edited,
    })
    .to_string()
}

/// The `bext` chunk from its array, or `None` when a field is missing or wrong.
fn decode_bext(v: &Value) -> Option<Bext> {
    Some(Bext {
        description: text(&v[0])?,
        originator: text(&v[1])?,
        originator_reference: text(&v[2])?,
        origination_date: text(&v[3])?,
        origination_time: text(&v[4])?,
        time_reference: v[5].as_u64()?,
        tail: unhex(&v[6])?,
        coding_history: text(&v[7])?,
    })
}

/// The metadata a record holds, or `None` when it is damaged.
fn decode(data: &str) -> Option<Metadata> {
    let v: Value = serde_json::from_str(data).ok()?;
    let mut info = Vec::new();
    for tag in v["info"].as_array()? {
        info.push((<[u8; 4]>::try_from(unhex(&tag[0])?).ok()?, unhex(&tag[1])?));
    }
    let xmp = match &v["xmp"] {
        Value::Null => None,
        x => Some(Xmp::parse(x.as_str()?.as_bytes()).ok()?),
    };
    Some(Metadata {
        bext: if v["bext"].is_null() { None } else { Some(decode_bext(&v["bext"])?) },
        info: InfoTags(info),
        info_edited: v["info_edited"].as_bool()?,
        ixml: if v["ixml"].is_null() { None } else { Some(unhex(&v["ixml"])?) },
        chnames: v["chnames"].as_array()?.iter().map(text).collect::<Option<_>>()?,
        chnames_edited: v["chnames_edited"].as_bool()?,
        xmp,
        xmp_problem: text(&v["xmp_problem"]),
        xmp_edited: v["xmp_edited"].as_bool()?,
    })
}

/// The metadata in force while the steps are walked, and the sources already made with it.
#[derive(Default)]
pub(super) struct Restore {
    now: Option<Metadata>,
    generation: usize,
    made: HashMap<(usize, usize), Arc<SourceFormat>>,
}

impl Restore {
    /// Take a record as the metadata from here on. On an error there is none from here on.
    pub(super) fn read(&mut self, data: &str) -> Result<(), String> {
        self.now = None;
        if data.len() > MAX_BYTES {
            return Err("it is too long".to_string());
        }
        self.now = Some(decode(data).ok_or("it is damaged")?);
        self.generation += 1;
        Ok(())
    }

    /// Give `state` that metadata; steps that shared a source still share one.
    pub(super) fn put(&mut self, state: &mut DocState) {
        let Some(meta) = &self.now else { return };
        let key = (Arc::as_ptr(state.source()) as usize, self.generation);
        let source = self.made.entry(key).or_insert_with(|| {
            let mut s = (**state.source()).clone();
            s.meta = meta.clone();
            Arc::new(s)
        });
        if let Ok(next) = state.with_parts(state.channels().to_vec(), state.sample_rate(), source.clone()) {
            *state = next;
        }
    }
}
