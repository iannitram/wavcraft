//! Vorbis comment block encoding for FLAC and Opus metadata.

/// The body of a Vorbis comment (the FLAC VORBIS_COMMENT block body; for Opus, the bytes after `OpusTags`).
/// Layout: u32 LE vendor length, vendor UTF-8, u32 LE comment count, then per comment u32 LE length and
/// the UTF-8 bytes of `KEY=value`. Entries whose key is empty or has a byte outside 0x20..=0x7D or is `=`
/// are skipped and not counted. Order and duplicates are kept.
pub fn vorbis_comment_body(vendor: &str, comments: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();

    // Step 1: Add vendor length and UTF-8 bytes
    let vendor_bytes = vendor.as_bytes();
    let vendor_len = u32::try_from(vendor_bytes.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&vendor_len.to_le_bytes());
    out.extend_from_slice(vendor_bytes);

    // Step 2 & 3: Filter comments and add them
    let mut comment_count = 0u32;
    let mut filtered_comments = Vec::new();

    for &(key, value) in comments {
        // Skip empty keys or keys with invalid bytes
        if key.is_empty() || key.bytes().any(|b| !(0x20..=0x7D).contains(&b) || b == b'=') {
            continue;
        }

        filtered_comments.push((key, value));
        comment_count += 1;
    }

    // Add comment count
    out.extend_from_slice(&comment_count.to_le_bytes());

    // Add each valid comment
    for (key, value) in filtered_comments {
        let key_value = format!("{}={}", key, value);
        let key_value_bytes = key_value.as_bytes();
        let len = u32::try_from(key_value_bytes.len()).unwrap_or(u32::MAX);

        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(key_value_bytes);
    }

    out
}
