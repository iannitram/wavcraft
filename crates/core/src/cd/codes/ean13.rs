//! EAN-13 validation and check-digit calculation.

/// Checks if an EAN-13 is valid.
pub fn is_valid_ean13(input: &str) -> bool {
    if input.len() != 13 {
        return false;
    }

    // Check if all characters are digits
    if !input.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }

    // Calculate check digit
    let check_digit = ean13_check_digit(input[..12].as_ref());
    match check_digit {
        Some(expected) => match input.chars().last() {
            Some(last_char) => match last_char.to_digit(10) {
                Some(actual) => actual as u8 == expected,
                None => false,
            },
            None => false,
        },
        None => false,
    }
}

/// Calculates the check digit for EAN-13.
pub fn ean13_check_digit(digits: &str) -> Option<u8> {
    if digits.len() != 12 {
        return None;
    }

    // Check if all characters are digits
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    let mut sum = 0;
    for (i, c) in digits.chars().enumerate() {
        let digit = c.to_digit(10)? as u8;
        if i % 2 == 0 {
            sum += digit; // Odd position (1-indexed)
        } else {
            sum += digit * 3; // Even position (1-indexed)
        }
    }

    Some((10 - sum % 10) % 10)
}
