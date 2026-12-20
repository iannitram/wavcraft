//! ISRC validation and normalization.

/// Checks if an ISRC is valid.
pub fn is_valid_isrc(input: &str) -> bool {
    normalize_isrc(input).is_some()
}

/// Normalizes an ISRC to uppercase without dashes.
pub fn normalize_isrc(input: &str) -> Option<String> {
    // Defensive ASCII guard
    if !input.is_ascii() {
        return None;
    }

    // Remove all dashes (but not whitespace) to get the cleaned version
    let cleaned: String = input.chars().filter(|c| *c != '-').collect();

    // Check if it's exactly 12 characters after cleaning
    if cleaned.len() != 12 {
        return None;
    }

    // Check if it's valid format: CC-XXX-YY-NNNNN
    let chars: Vec<char> = cleaned.chars().collect();

    // Check country code (first 2 characters): ASCII letters
    if !chars[0].is_ascii_alphabetic() || !chars[1].is_ascii_alphabetic() {
        return None;
    }

    // Check registrant (characters 3-5): ASCII letters or digits
    if !chars[2].is_ascii_alphanumeric() || !chars[3].is_ascii_alphanumeric() || !chars[4].is_ascii_alphanumeric() {
        return None;
    }

    // Check year (characters 6-7): ASCII digits
    if !chars[5].is_ascii_digit() || !chars[6].is_ascii_digit() {
        return None;
    }

    // Check designation (characters 8-12): ASCII digits
    if !chars[7].is_ascii_digit()
        || !chars[8].is_ascii_digit()
        || !chars[9].is_ascii_digit()
        || !chars[10].is_ascii_digit()
        || !chars[11].is_ascii_digit()
    {
        return None;
    }

    // If there are dashes, they must be at specific positions (2, 6, 9 for 12-char input)
    if input.contains('-') {
        // For a valid ISRC with dashes, the pattern must be:
        // CC-XXX-YY-NNNNN -> CC-XXX-YY-NNNNN (15 chars total)
        // Dashes at positions 2, 6, 9 (0-indexed)
        let mut dash_positions = Vec::new();
        for (i, c) in input.chars().enumerate() {
            if c == '-' {
                dash_positions.push(i);
            }
        }

        // If there are dashes, they must be exactly at positions 2, 6, 9
        if dash_positions != [2, 6, 9] {
            return None;
        }
    }

    // Normalize to uppercase
    Some(cleaned.to_uppercase())
}
