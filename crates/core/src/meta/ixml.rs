//! Channel-mask labels and iXML `TRACK_LIST` channel name parsing and minimal-diff rewriting.

/// Speaker labels of a `WAVE_FORMAT_EXTENSIBLE` channel mask, in bit order.
const MASK_LABELS: [&str; 18] = ["L", "R", "C", "LFE", "BL", "BR", "FLC", "FRC", "BC", "SL", "SR", "TC", "TFL", "TFC", "TFR", "TBL", "TBC", "TBR"];

/// The labels of the set bits of `mask`, one per channel (empty strings where the mask has fewer
/// speakers than channels, or no mask).
pub fn mask_names(mask: u32, channels: usize) -> Vec<String> {
    let mut out: Vec<String> = (0..MASK_LABELS.len()).filter(|b| mask >> b & 1 == 1).map(|b| MASK_LABELS[b].to_string()).collect();
    out.resize(channels, String::new());
    out.truncate(channels);
    out
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The text between `<tag>` and `</tag>` in `s`, as byte offsets of the inside.
fn element(s: &str, tag: &str) -> Option<(usize, usize)> {
    let open = format!("<{tag}>");
    let start = s.find(&open)? + open.len();
    let end = start + s[start..].find(&format!("</{tag}>"))?;
    Some((start, end))
}

/// The `TRACK` elements of the iXML `TRACK_LIST`: (inside start, inside end, channel index).
fn ixml_tracks(s: &str) -> Vec<(usize, usize, usize)> {
    let Some((ls, le)) = element(s, "TRACK_LIST") else { return Vec::new() };
    let mut out = Vec::new();
    let mut at = ls;
    while let Some(o) = s[at..le].find("<TRACK>") {
        let start = at + o + 7;
        let Some(c) = s[start..le].find("</TRACK>") else { break };
        let end = start + c;
        let inner = &s[start..end];
        let idx = element(inner, "INTERLEAVE_INDEX").and_then(|(a, b)| inner[a..b].trim().parse::<usize>().ok()).and_then(|i| i.checked_sub(1));
        out.push((start, end, idx.unwrap_or(out.len())));
        at = end;
    }
    out
}

/// The body without its trailing zero bytes as text, and those zeros.
fn ixml_text(raw: &[u8]) -> Option<(&str, &[u8])> {
    let n = raw.iter().rposition(|&b| b != 0).map_or(0, |p| p + 1);
    Some((std::str::from_utf8(&raw[..n]).ok()?, &raw[n..]))
}

/// The channel names an iXML body holds (index = channel; empty where none).
pub fn ixml_names(raw: &[u8], channels: usize) -> Vec<String> {
    let mut names = vec![String::new(); channels];
    let Some((s, _)) = ixml_text(raw) else { return names };
    for (a, b, ch) in ixml_tracks(s) {
        if let (Some(slot), Some((x, y))) = (names.get_mut(ch), element(&s[a..b], "NAME")) {
            *slot = xml_unescape(s[a + x..a + y].trim());
        }
    }
    names
}

fn track_xml(i: usize, name: &str) -> String {
    format!(
        "<TRACK>\n<CHANNEL_INDEX>{0}</CHANNEL_INDEX>\n<INTERLEAVE_INDEX>{0}</INTERLEAVE_INDEX>\n<NAME>{1}</NAME>\n</TRACK>\n",
        i + 1,
        xml_escape(name)
    )
}

/// `raw` (the iXML a file had, if any) with the channel names set to `names`: only the `NAME`
/// elements (and what a missing track needs) change; every other byte stays. A name that
/// already reads the same is not touched. An iXML that is not UTF-8 is returned as it was.
pub fn ixml_with_names(raw: Option<&[u8]>, names: &[String]) -> Vec<u8> {
    let Some(raw) = raw else {
        let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<BWFXML>\n<IXML_VERSION>1.5</IXML_VERSION>\n<TRACK_LIST>\n");
        s.push_str(&format!("<TRACK_COUNT>{}</TRACK_COUNT>\n", names.len()));
        for (i, n) in names.iter().enumerate() {
            s.push_str(&track_xml(i, n));
        }
        s.push_str("</TRACK_LIST>\n</BWFXML>\n");
        return s.into_bytes();
    };
    let Some((s, zeros)) = ixml_text(raw) else { return raw.to_vec() };
    let tracks = ixml_tracks(s);
    // (position, replaced length, new text), applied from the end so offsets stay true.
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut seen = vec![false; names.len()];
    for &(a, b, ch) in &tracks {
        let Some(want) = names.get(ch) else { continue };
        seen[ch] = true;
        let inner = &s[a..b];
        match element(inner, "NAME") {
            Some((x, y)) if xml_unescape(inner[x..y].trim()) != *want => edits.push((a + x, y - x, xml_escape(want))),
            Some(_) => {}
            None if !want.is_empty() => edits.push((b, 0, format!("<NAME>{}</NAME>\n", xml_escape(want)))),
            None => {}
        }
    }
    let missing: String = names.iter().enumerate().filter(|(i, n)| !seen[*i] && !n.is_empty()).map(|(i, n)| track_xml(i, n)).collect();
    if !missing.is_empty() {
        if let Some((_, le)) = element(s, "TRACK_LIST") {
            edits.push((le, 0, missing));
            if let Some((a, b)) = element(s, "TRACK_COUNT") {
                let count = names.len().max(tracks.iter().map(|t| t.2 + 1).max().unwrap_or(0));
                edits.push((a, b - a, count.to_string()));
            }
        } else {
            let block = format!("<TRACK_LIST>\n<TRACK_COUNT>{}</TRACK_COUNT>\n{missing}</TRACK_LIST>\n", names.len());
            edits.push((s.rfind("</BWFXML>").unwrap_or(s.len()), 0, block));
        }
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = s.to_string();
    for (at, len, text) in edits {
        out.replace_range(at..at + len, &text);
    }
    let mut bytes = out.into_bytes();
    bytes.extend_from_slice(zeros);
    bytes
}
