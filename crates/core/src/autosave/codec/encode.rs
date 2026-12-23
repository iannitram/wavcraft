use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;

use super::super::Snapshot;
use super::MAGIC;
use super::checksum::fnv1a;
use super::format::{encoding_name, esc, format_name, sample_name};
use super::state;
use crate::doc::{Channel, SourceFormat};
use crate::store::{BlockId, BlockRef};

/// The journal's text for `snap`. `next_id` is the store's next block id.
pub(in super::super) fn encode(snap: &Snapshot, next_id: u64) -> Result<String, String> {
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
    let own = state::records(snap);
    let given = snap.extras.iter().enumerate().take(snap.steps.len()).flat_map(|(i, list)| list.iter().map(move |x| (i, x)));
    for (i, x) in given.chain(own.iter().map(|(i, x)| (*i, x))) {
        if x.key.is_empty() {
            return Err("an extra record has no key".to_string());
        }
        let _ = writeln!(o, "extra {i} {} {} {}", esc(&x.key), x.version, esc(&x.data));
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
