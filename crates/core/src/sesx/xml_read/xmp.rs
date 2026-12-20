//! Embedded XMP session marker parser (`<xmpMetadata>` / `xmpDM:markers`).

use quick_xml::Reader;
use quick_xml::events::Event;
use soundcraft_model::time::Samples;

/// Extract `xmpDM:markers` from raw `<xmpMetadata><![CDATA[...]]></xmpMetadata>` text.
/// Non-finite `frameRate` or `duration` values are ignored, and markers with non-finite `startTime` are skipped.
pub(in crate::sesx) fn parse_xmp_markers(xmp_outer: &str, session_rate: u32) -> Vec<(String, Samples, Samples, String)> {
    let inner = match (xmp_outer.find("<x:xmpmeta"), xmp_outer.rfind("</x:xmpmeta>")) {
        (Some(s), Some(e)) if e > s => &xmp_outer[s..e + "</x:xmpmeta>".len()],
        _ => xmp_outer,
    };
    let mut reader = Reader::from_str(inner);
    let mut in_markers = false;
    let mut in_item = false;
    let mut active_field: Option<String> = None;
    let mut frame_rate: f64 = f64::from(session_rate.max(1));
    let mut in_frame_rate = false;

    let mut cur_name = String::new();
    let mut cur_comment = String::new();
    let mut cur_start: Option<f64> = None;
    let mut cur_dur: f64 = 0.0;
    let mut depth_in_item = 0u32;
    let mut out = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(se)) => {
                let tag = String::from_utf8_lossy(se.name().as_ref()).into_owned();
                if tag.ends_with("frameRate") {
                    in_frame_rate = true;
                } else if tag.ends_with("markers") {
                    in_markers = true;
                } else if in_markers && tag.ends_with("li") && !in_item {
                    in_item = true;
                    depth_in_item = 1;
                    cur_name.clear();
                    cur_comment.clear();
                    cur_start = None;
                    cur_dur = 0.0;
                } else if in_item {
                    depth_in_item += 1;
                    if depth_in_item == 2 {
                        active_field = Some(tag);
                    }
                }
            }
            Ok(Event::Text(t)) => {
                if let Ok(decoded) = t.decode()
                    && let Ok(val) = quick_xml::escape::unescape(&decoded)
                {
                    let v = val.trim();
                    if in_frame_rate && !v.is_empty() {
                        let digits = v.strip_prefix('f').unwrap_or(v);
                        if let Ok(r) = digits.parse::<f64>()
                            && r.is_finite()
                            && r > 0.0
                        {
                            frame_rate = r;
                        }
                    } else if let Some(ref field) = active_field {
                        if field.ends_with("startTime") {
                            cur_start = v.parse::<f64>().ok().filter(|x| x.is_finite());
                        } else if field.ends_with("duration") {
                            cur_dur = v.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(0.0);
                        } else if field.ends_with("name") {
                            cur_name.push_str(v);
                        } else if field.ends_with("comment") {
                            cur_comment.push_str(v);
                        }
                    }
                }
            }
            Ok(Event::End(ee)) => {
                let tag = String::from_utf8_lossy(ee.name().as_ref()).into_owned();
                if tag.ends_with("frameRate") {
                    in_frame_rate = false;
                } else if tag.ends_with("markers") {
                    in_markers = false;
                } else if in_item {
                    if depth_in_item == 2 {
                        active_field = None;
                    }
                    depth_in_item = depth_in_item.saturating_sub(1);
                    if depth_in_item == 0 {
                        in_item = false;
                        if let Some(st) = cur_start
                            && st.is_finite()
                        {
                            let dur = if cur_dur.is_finite() { cur_dur.max(0.0) } else { 0.0 };
                            let scale = f64::from(session_rate.max(1)) / frame_rate.max(1.0);
                            let s0 = (st * scale).round().max(0.0) as Samples;
                            let s1 = ((st + dur) * scale).round().max(s0 as f64) as Samples;
                            let nm = if cur_name.is_empty() { format!("Marker {}", out.len() + 1) } else { cur_name.clone() };
                            out.push((nm, s0, s1, cur_comment.clone()));
                        }
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_xmp_markers_rejects_non_finite_values() {
        let xml = r#"<x:xmpmeta><rdf:RDF><rdf:Description>
            <xmpDM:frameRate>fNaN</xmpDM:frameRate>
            <xmpDM:markers><rdf:Seq>
                <rdf:li rdf:parseType="Resource">
                    <xmpDM:startTime>NaN</xmpDM:startTime>
                    <xmpDM:duration>100</xmpDM:duration>
                    <xmpDM:name>BadNaN</xmpDM:name>
                </rdf:li>
                <rdf:li rdf:parseType="Resource">
                    <xmpDM:startTime>inf</xmpDM:startTime>
                    <xmpDM:duration>100</xmpDM:duration>
                    <xmpDM:name>BadInf</xmpDM:name>
                </rdf:li>
                <rdf:li rdf:parseType="Resource">
                    <xmpDM:startTime>48000</xmpDM:startTime>
                    <xmpDM:duration>inf</xmpDM:duration>
                    <xmpDM:name>GoodStartBadDur</xmpDM:name>
                </rdf:li>
            </rdf:Seq></xmpDM:markers>
        </rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let markers = parse_xmp_markers(xml, 48_000);
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].0, "GoodStartBadDur");
        assert_eq!((markers[0].1, markers[0].2), (48_000, 48_000));
    }
}
