//! UPC-A validation and check-digit calculation.

/// Calculates the check digit for UPC-A.
pub fn upc_a_check_digit(digits: &str) -> Option<u8> {
    // Must be exactly 11 ASCII digits
    if digits.len() != 11 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    let mut sum = 0;
    for (i, c) in digits.chars().enumerate() {
        let digit = c.to_digit(10)? as u8;
        // Odd positions (1-indexed) are multiplied by 3, even positions by 1
        if (i + 1) % 2 == 1 {
            sum += digit * 3;
        } else {
            sum += digit;
        }
    }

    Some((10 - sum % 10) % 10)
}

/// Checks if a UPC-A is valid.
pub fn is_valid_upc_a(input: &str) -> bool {
    // Must be exactly 12 ASCII digits
    if input.len() != 12 || !input.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }

    // Get the check digit from the last character
    let last_digit = input.chars().last();
    let last_digit_value = match last_digit {
        Some(d) => match d.to_digit(10) {
            Some(d) => d as u8,
            None => return false,
        },
        None => return false,
    };

    // Calculate the expected check digit
    let expected_check_digit = upc_a_check_digit(&input[..11]);
    match expected_check_digit {
        Some(expected) => last_digit_value == expected,
        None => false,
    }
}
