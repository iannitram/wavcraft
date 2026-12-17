use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

use soundcraft_audio_io::{BwfInfo, FileFormat, SampleFormat};

use super::{Extra, Snapshot};
use crate::doc::{Channel, ChunkInfo, SourceFormat};
use crate::markers::Marker;
use crate::store::{BlockId, BlockRef, Encoding};

/// Version 2 records each step's own sample rate and source, and per-step [`Extra`] records.
/// (Version 1 never shipped: it kept one rate and source for all steps.)
const MAGIC: &str = "wavcraft-journal 2";

/// The 64-bit FNV-1a hash of `bytes`.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// `body` with its checksum line appended: `body`, then `sum `, then [`fnv1a`] of `body`'s bytes
/// as 16 lowercase hex digits, then `\n`.
pub fn seal(body: &str) -> String {
    format!("{}sum {:016x}\n", body, fnv1a(body.as_bytes()))
}

/// The body of a sealed journal text, if its checksum line is there and matches.
pub fn unseal(text: &str) -> Result<&str, String> {
    let pos = text.rfind("sum ").ok_or("no checksum line (the journal is cut short)".to_string())?;

    let body = &text[..pos];
    let tail = &text[pos..];

    let expected_checksum = format!("{:016x}", fnv1a(body.as_bytes()));
    let actual_checksum = tail.trim_end().strip_prefix("sum ").unwrap_or("").trim();

    if actual_checksum == expected_checksum { Ok(body) } else { Err("the checksum does not match (the journal is damaged)".to_string()) }
}

/// A token for a free-form string: bytes other than letters, digits and `-_./~` become `%XX`;
/// the empty string is `%%`.
fn esc(s: &str) -> String {
    if s.is_empty() {
        return "%%".to_string();
    }
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_./~".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn unesc(t: &str) -> Result<String, String> {
    if t == "%%" {
        return Ok(String::new());
    }
    let b = t.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = t.get(i + 1..i + 3).ok_or("a damaged escape")?;
            out.push(u8::from_str_radix(hex, 16).map_err(|_| "a damaged escape")?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "text that is not UTF-8".to_string())
}

/// A block encoding's name in the journal.
fn encoding_name(e: Encoding) -> &'static str {
    match e {
        Encoding::F32 => "f32",
        Encoding::I16 => "i16",
        Encoding::I24 => "i24",
    }
}

fn encoding_from_name(name: &str) -> Option<Encoding> {
    Some(match name {
        "f32" => Encoding::F32,
        "i16" => Encoding::I16,
        "i24" => Encoding::I24,
        _ => return None,
    })
}

fn format_name(f: FileFormat) -> &'static str {
    match f {
        FileFormat::Wav => "Wav",
        FileFormat::Aiff => "Aiff",
        FileFormat::Flac => "Flac",
        FileFormat::Mp3 => "Mp3",
        FileFormat::Ogg => "Ogg",
        FileFormat::Aac => "Aac",
        FileFormat::Alac => "Alac",
        FileFormat::Caf => "Caf",
        _ => "Other",
    }
}

fn format_from(n: &str) -> FileFormat {
    match n {
        "Wav" => FileFormat::Wav,
        "Aiff" => FileFormat::Aiff,
        "Flac" => FileFormat::Flac,
        "Mp3" => FileFormat::Mp3,
        "Ogg" => FileFormat::Ogg,
        "Aac" => FileFormat::Aac,
        "Alac" => FileFormat::Alac,
        "Caf" => FileFormat::Caf,
        _ => FileFormat::Other,
    }
}

fn sample_name(f: SampleFormat) -> &'static str {
    match f {
        SampleFormat::Int8 => "Int8",
        SampleFormat::Int16 => "Int16",
        SampleFormat::Int24 => "Int24",
        SampleFormat::Int32 => "Int32",
        SampleFormat::Float32 => "Float32",
        SampleFormat::Float64 => "Float64",
        _ => "Compressed",
    }
}

fn sample_from(n: &str) -> SampleFormat {
    match n {
        "Int8" => SampleFormat::Int8,
        "Int16" => SampleFormat::Int16,
        "Int24" => SampleFormat::Int24,
        "Int32" => SampleFormat::Int32,
        "Float32" => SampleFormat::Float32,
        "Float64" => SampleFormat::Float64,
        _ => SampleFormat::Compressed,
    }
}

/// The journal's text for `snap`. `next_id` is the store's next block id.
pub(super) fn encode(snap: &Snapshot, next_id: u64) -> Result<String, String> {
    if snap.cursor >= snap.steps.len() {
        return Err("the cursor is past the steps".to_string());
    }
    let mut o = String::new();
    let _ = writeln!(o, "{MAGIC}");
    let _ = writeln!(o, "next-id {next_id}");
    // Distinct sources (states share most of them), written before the steps that name them.
    let mut sources: Vec<&Arc<SourceFormat>> = Vec::new();
    let mut source_index: HashMap<usize, usize> = HashMap::new();
    for (_, st) in &snap.steps {
        source_index.entry(Arc::as_ptr(st.source()) as usize).or_insert_with(|| {
            sources.push(st.source());
            sources.len() - 1
        });
    }
    for (i, src) in sources.iter().enumerate() {
        let _ = writeln!(o, "source {i}");
        encode_source(&mut o, src);
    }
    // Distinct blocks and distinct channels (states share most of both).
    let mut blocks: BTreeMap<BlockId, BlockRef> = BTreeMap::new();
    let mut chans: Vec<&Arc<Channel>> = Vec::new();
    let mut chan_index: HashMap<usize, usize> = HashMap::new();
    let mut step_chans: Vec<Vec<usize>> = Vec::new();
    for (_, st) in &snap.steps {
        let mut idx = Vec::new();
        for ch in st.channels() {
            let key = Arc::as_ptr(ch) as usize;
            let i = *chan_index.entry(key).or_insert_with(|| {
                chans.push(ch);
                chans.len() - 1
            });
            idx.push(i);
        }
        step_chans.push(idx);
    }
    for ch in &chans {
        for p in ch.pieces() {
            let b = *p.block().block();
            if !b.is_zero() {
                blocks.insert(b.id, b);
            }
        }
    }
    for b in blocks.values() {
        let _ = writeln!(o, "block {} {} {} {} {}", b.id.0, b.pack, b.byte_offset, b.frames, encoding_name(b.encoding));
    }
    for (i, ch) in chans.iter().enumerate() {
        let _ = writeln!(o, "chan {i} {}", ch.piece_count());
        for p in ch.pieces() {
            let _ = writeln!(o, "p {} {} {}", p.block().block().id.0, p.offset(), p.len());
        }
    }
    for ((label, st), idx) in snap.steps.iter().zip(&step_chans) {
        let list: Vec<String> = idx.iter().map(usize::to_string).collect();
        let src = source_index[&(Arc::as_ptr(st.source()) as usize)];
        let _ = writeln!(o, "step {} {} {src} {}", esc(label), st.sample_rate(), list.join(" "));
    }
    // Markers per step: `marks <step> <next id>`, then one `mark` line per marker. A step with no
    // markers and no ids used writes nothing (an old journal reads as none).
    for (i, (_, st)) in snap.steps.iter().enumerate() {
        let m = st.markers();
        if m.is_empty() && m.next_id() == 0 {
            continue;
        }
        let _ = writeln!(o, "marks {i} {}", m.next_id());
        for k in m.iter() {
            let _ = writeln!(o, "mark {i} {} {} {} {}", k.id, k.start, k.end, esc(&k.name));
        }
    }
    for (i, list) in snap.extras.iter().enumerate().take(snap.steps.len()) {
        for x in list {
            if x.key.is_empty() {
                return Err("an extra record has no key".to_string());
            }
            let _ = writeln!(o, "extra {i} {} {} {}", esc(&x.key), x.version, esc(&x.data));
        }
    }
    let _ = writeln!(o, "cursor {}", snap.cursor);
    let sum = fnv1a(o.as_bytes());
    let _ = writeln!(o, "sum {sum:016x}");
    Ok(o)
}

fn encode_source(o: &mut String, src: &SourceFormat) {
    let _ = writeln!(o, "src-path {}", esc(&src.path.to_string_lossy()));
    let _ = writeln!(o, "src-format {}", format_name(src.format));
    let _ = writeln!(o, "src-sample {}", sample_name(src.sample_format));
    let _ = writeln!(o, "src-rate {}", src.sample_rate);
    let _ = writeln!(o, "src-channels {}", src.channels);
    let _ = writeln!(o, "src-rf64 {}", u8::from(src.rf64));
    if let Some(b) = &src.bwf {
        let _ = writeln!(
            o,
            "src-bwf {} {} {} {} {} {}",
            esc(&b.description),
            esc(&b.originator),
            esc(&b.originator_reference),
            esc(&b.origination_date),
            esc(&b.origination_time),
            b.time_reference
        );
    }
    for c in &src.chunks {
        let _ = writeln!(o, "src-chunk {} {} {}", c.id.iter().map(|b| format!("{b:02x}")).collect::<String>(), c.offset, c.size);
    }
    for w in &src.warnings {
        let _ = writeln!(o, "src-warn {}", esc(w));
    }
}

/// A journal read back, not yet tied to a store.
pub(super) struct Parsed {
    pub(super) next_id: u64,
    pub(super) sources: Vec<SourceFormat>,
    pub(super) blocks: Vec<BlockRef>,
    pub(super) chans: Vec<Vec<(u64, u32, u32)>>,
    pub(super) steps: Vec<ParsedStep>,
    /// Per step with a `marks` line: its step index and next marker id.
    pub(super) marks: Vec<(usize, u64)>,
    /// Per `mark` line: its step index and the marker.
    pub(super) mark_items: Vec<(usize, Marker)>,
    pub(super) extras: Vec<(usize, Extra)>,
    pub(super) cursor: usize,
}

/// A step as read: label, sample rate, source index, channel indexes.
pub(super) struct ParsedStep {
    pub(super) label: String,
    pub(super) rate: u32,
    pub(super) source: usize,
    pub(super) chans: Vec<usize>,
}

/// The source the `src-*` line being read belongs to (the last `source` line).
fn src_mut(sources: &mut [SourceFormat]) -> Result<&mut SourceFormat, String> {
    sources.last_mut().ok_or_else(|| "a source line before any source".to_string())
}

pub(super) fn decode(text: &str) -> Result<Parsed, String> {
    let sum_at = text.rfind("sum ").ok_or("no checksum line (the journal is cut short)")?;
    let (body, tail) = text.split_at(sum_at);
    if tail.trim_end().strip_prefix("sum ").map(str::trim) != Some(&format!("{:016x}", fnv1a(body.as_bytes()))) {
        return Err("the checksum does not match (the journal is damaged)".to_string());
    }
    let mut lines = body.lines();
    if lines.next() != Some(MAGIC) {
        return Err("not a journal this version reads".to_string());
    }
    let num =
        |t: Option<&str>| -> Result<u64, String> { t.ok_or("a line is too short")?.parse::<u64>().map_err(|_| "a number is wrong".to_string()) };
    let mut p = Parsed {
        next_id: 0,
        sources: Vec::new(),
        blocks: Vec::new(),
        chans: Vec::new(),
        steps: Vec::new(),
        marks: Vec::new(),
        mark_items: Vec::new(),
        extras: Vec::new(),
        cursor: usize::MAX,
    };
    for line in lines {
        let mut t = line.split_whitespace();
        match t.next() {
            Some("next-id") => p.next_id = num(t.next())?,
            Some("source") => {
                if num(t.next())? != p.sources.len() as u64 {
                    return Err("sources out of order".to_string());
                }
                let mut src = SourceFormat::synthetic(1, 1);
                src.chunks.clear();
                p.sources.push(src);
            }
            Some("src-path") => src_mut(&mut p.sources)?.path = PathBuf::from(unesc(t.next().ok_or("a line is too short")?)?),
            Some("src-format") => src_mut(&mut p.sources)?.format = format_from(t.next().unwrap_or("")),
            Some("src-sample") => src_mut(&mut p.sources)?.sample_format = sample_from(t.next().unwrap_or("")),
            Some("src-rate") => src_mut(&mut p.sources)?.sample_rate = u32::try_from(num(t.next())?).map_err(|_| "a rate is too big")?,
            Some("src-channels") => src_mut(&mut p.sources)?.channels = u16::try_from(num(t.next())?).map_err(|_| "too many channels")?,
            Some("src-rf64") => src_mut(&mut p.sources)?.rf64 = num(t.next())? != 0,
            Some("src-bwf") => {
                let mut f = || unesc(t.next().unwrap_or(""));
                let (description, originator, originator_reference, origination_date, origination_time) = (f()?, f()?, f()?, f()?, f()?);
                let time_reference = num(t.next())?;
                src_mut(&mut p.sources)?.bwf =
                    Some(BwfInfo { description, originator, originator_reference, origination_date, origination_time, time_reference });
            }
            Some("src-chunk") => {
                let hex = t.next().ok_or("a line is too short")?;
                let mut id = [0u8; 4];
                for (i, b) in id.iter_mut().enumerate() {
                    *b = u8::from_str_radix(hex.get(i * 2..i * 2 + 2).ok_or("a chunk id is wrong")?, 16).map_err(|_| "a chunk id is wrong")?;
                }
                src_mut(&mut p.sources)?.chunks.push(ChunkInfo { id, offset: num(t.next())?, size: num(t.next())? });
            }
            Some("src-warn") => src_mut(&mut p.sources)?.warnings.push(unesc(t.next().ok_or("a line is too short")?)?),
            Some("block") => p.blocks.push(BlockRef {
                id: BlockId(num(t.next())?),
                pack: u32::try_from(num(t.next())?).map_err(|_| "a pack number is too big")?,
                byte_offset: num(t.next())?,
                frames: u32::try_from(num(t.next())?).map_err(|_| "a block is too long")?,
                // A journal from before the encoding was written reads as f32, the only one then.
                encoding: match t.next() {
                    None => Encoding::F32,
                    Some(name) => encoding_from_name(name).ok_or("a block's encoding is unknown")?,
                },
            }),
            Some("chan") => {
                if num(t.next())? != p.chans.len() as u64 {
                    return Err("channels out of order".to_string());
                }
                let n = num(t.next())?;
                p.chans.push(Vec::with_capacity(usize::try_from(n.min(1 << 20)).unwrap_or(0)));
            }
            Some("p") => {
                let piece = (
                    num(t.next())?,
                    u32::try_from(num(t.next())?).map_err(|_| "a piece is too long")?,
                    u32::try_from(num(t.next())?).map_err(|_| "a piece is too long")?,
                );
                p.chans.last_mut().ok_or("a piece before any channel")?.push(piece);
            }
            Some("step") => {
                let label = unesc(t.next().ok_or("a line is too short")?)?;
                let rate = u32::try_from(num(t.next())?).map_err(|_| "a rate is too big")?;
                let source = usize::try_from(num(t.next())?).map_err(|_| "a source index is too big")?;
                let chans = t.map(|x| x.parse::<usize>().map_err(|_| "a channel index is wrong".to_string())).collect::<Result<Vec<_>, _>>()?;
                p.steps.push(ParsedStep { label, rate, source, chans });
            }
            Some("marks") => {
                let step = usize::try_from(num(t.next())?).map_err(|_| "a step index is too big")?;
                p.marks.push((step, num(t.next())?));
            }
            Some("mark") => {
                let step = usize::try_from(num(t.next())?).map_err(|_| "a step index is too big")?;
                let id = num(t.next())?;
                let start = num(t.next())?;
                let end = num(t.next())?;
                let name = unesc(t.next().ok_or("a line is too short")?)?;
                // Colour and description are not in the journal (the line format is fixed).
                p.mark_items.push((step, Marker { id, name, start, end, description: String::new(), color: 0 }));
            }
            Some("extra") => {
                let step = usize::try_from(num(t.next())?).map_err(|_| "a step index is too big")?;
                let key = unesc(t.next().ok_or("a line is too short")?)?;
                let version = u32::try_from(num(t.next())?).map_err(|_| "a version is too big")?;
                let data = unesc(t.next().ok_or("a line is too short")?)?;
                if key.is_empty() {
                    return Err("an extra record has no key".to_string());
                }
                p.extras.push((step, Extra { key, version, data }));
            }
            Some("cursor") => p.cursor = usize::try_from(num(t.next())?).map_err(|_| "the cursor is too big")?,
            Some(other) => return Err(format!("a line this version does not know: {other}")),
            None => {}
        }
    }
    if p.steps.is_empty() || p.cursor >= p.steps.len() || p.next_id == 0 || p.steps.iter().any(|s| s.rate == 0) {
        return Err("the journal is incomplete".to_string());
    }
    if p.steps.iter().any(|s| s.source >= p.sources.len()) {
        return Err("a step names a source that is not there".to_string());
    }
    if p.extras.iter().any(|(i, _)| *i >= p.steps.len()) {
        return Err("an extra record names a step that is not there".to_string());
    }
    if p.marks.iter().any(|(i, _)| *i >= p.steps.len()) || p.mark_items.iter().any(|(i, _)| *i >= p.steps.len()) {
        return Err("a marker names a step that is not there".to_string());
    }
    Ok(p)
}
