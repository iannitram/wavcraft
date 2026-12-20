use super::*;

#[test]
fn isrc_valid_table() {
    let valid_isrcs = ["USRC17607839", "US-RC1-76-07839", "usrc17607839", "GBAYE0601498", "QZES40000001", "us-rc1-76-07839"];

    for isrc in &valid_isrcs {
        assert!(is_valid_isrc(isrc));
    }
}

#[test]
fn isrc_invalid_table() {
    let invalid_isrcs = [
        "USRC1760783",     // 11 characters
        "USRC176078390",   // 13 characters
        "USRC17607839X",   // 13 characters with letter
        "1SRC17607839",    // first character is a digit
        "USRC1X607839",    // year characters are X6
        "US-RC17-607839",  // dash after 6th character
        "US RC1 76 07839", // spaces
        "",                // empty string
    ];

    for isrc in &invalid_isrcs {
        assert!(!is_valid_isrc(isrc));
        assert_eq!(normalize_isrc(isrc), None);
    }
}

#[test]
fn isrc_normalizes_to_uppercase_without_dashes() {
    let test_cases = [
        ("USRC17607839", "USRC17607839"),
        ("US-RC1-76-07839", "USRC17607839"),
        ("usrc17607839", "USRC17607839"),
        ("us-rc1-76-07839", "USRC17607839"),
        ("GBAYE0601498", "GBAYE0601498"),
        ("QZES40000001", "QZES40000001"),
    ];

    for (input, expected) in &test_cases {
        assert_eq!(normalize_isrc(input), Some(expected.to_string()));
    }
}

#[test]
fn isrc_ascii_guard_regression() {
    // These should all return None due to non-ASCII characters
    let non_ascii_inputs = ["USRC176078é", "ÜSRC17607839", "USRC1760783🎵", "USRC17607839\u{301}", "éééééé"];

    for input in &non_ascii_inputs {
        assert_eq!(normalize_isrc(input), None);
        assert!(!is_valid_isrc(input));
    }

    // This should still work
    assert_eq!(normalize_isrc("USRC17607839"), Some("USRC17607839".to_string()));
}

#[test]
fn ean13_valid_table() {
    let valid_eans = ["4006381333931", "5901234123457", "0012345678905", "9780306406157"];

    for ean in &valid_eans {
        assert!(is_valid_ean13(ean));
    }
}

#[test]
fn ean13_invalid_table() {
    let invalid_eans = [
        "4006381333932",    // check digit should be 1
        "400638133393",     // 12 digits
        "40063813339311",   // 14 digits
        "400638133393A",    // letter
        "4006 3813 3393 1", // spaces
        "",                 // empty string
    ];

    for ean in &invalid_eans {
        assert!(!is_valid_ean13(ean));
    }
}

#[test]
fn ean13_check_digit_known_values() {
    let test_cases = [("400638133393", Some(1)), ("590123412345", Some(7)), ("001234567890", Some(5)), ("978030640615", Some(7))];

    for (digits, expected) in &test_cases {
        assert_eq!(ean13_check_digit(digits), *expected);
    }
}

#[test]
fn ean13_check_digit_rejects_bad_input() {
    let bad_inputs = [
        "40063813339",   // 11 digits
        "40063813339A",  // contains letter
        "",              // empty string
        "4006381333931", // 13 digits
    ];

    for input in &bad_inputs {
        assert_eq!(ean13_check_digit(input), None);
    }
}

#[test]
fn upc_a_check_digit_valid() {
    // Test cases from the brief: upc_a_check_digit("03600029145") should be Some(2)
    assert_eq!(upc_a_check_digit("03600029145"), Some(2));

    // Additional test cases
    assert_eq!(upc_a_check_digit("00000000000"), Some(0));
    assert_eq!(upc_a_check_digit("12345678901"), Some(2));
    assert_eq!(upc_a_check_digit("99999999999"), Some(3));
}

#[test]
fn upc_a_check_digit_invalid() {
    // Test invalid inputs
    assert_eq!(upc_a_check_digit("0360002914"), None); // 10 digits
    assert_eq!(upc_a_check_digit("036000291452"), None); // 12 digits
    assert_eq!(upc_a_check_digit("0360002914A"), None); // contains letter
    assert_eq!(upc_a_check_digit(""), None); // empty string
    assert_eq!(upc_a_check_digit("0360002914é"), None); // contains non-ASCII
}

#[test]
fn is_valid_upc_a_valid() {
    // Test the classic valid UPC-A from the brief
    assert!(is_valid_upc_a("036000291452"));

    // Additional valid cases
    assert!(is_valid_upc_a("000000000000"));
    assert!(is_valid_upc_a("123456789012"));
}

#[test]
fn is_valid_upc_a_invalid() {
    // Test invalid UPC-A numbers
    assert!(!is_valid_upc_a("036000291453")); // Wrong check digit
    assert!(!is_valid_upc_a("03600029145")); // 11 digits
    assert!(!is_valid_upc_a("0360002914522")); // 13 digits
    assert!(!is_valid_upc_a("03600029145A")); // Contains letter
    assert!(!is_valid_upc_a("036000291 452")); // Contains space
    assert!(!is_valid_upc_a("03600029145é")); // Contains non-ASCII
    assert!(!is_valid_upc_a("")); // Empty string
}

#[test]
fn upc_a_equivalence_with_ean13() {
    // The brief states that is_valid_ean13("0036000291452") should be true
    // This is because UPC-A "036000291452" becomes EAN-13 "0036000291452"
    assert!(is_valid_ean13("0036000291452"));
}
