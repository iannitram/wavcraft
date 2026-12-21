//! Tests for the named colour palette and `#RRGGBB` parsing/formatting.

use wavcraft_core::multitrack::track_info::{default_color, format_color, palette, parse_color};

use super::msg;

#[test]
fn the_palette_is_eight_distinct_named_colours() {
    let p = palette();
    assert_eq!(p.len(), 8);
    assert_eq!(p[0], ("Red", [220, 60, 60]));
    assert_eq!(p[7], ("Pink", [220, 100, 160]));
    for (i, (name, color)) in p.iter().enumerate() {
        assert!(!name.is_empty());
        for (j, (n2, c2)) in p.iter().enumerate() {
            if i != j {
                assert_ne!(name, n2, "names {i} and {j}");
                assert_ne!(color, c2, "colours {i} and {j}");
            }
        }
    }
}

#[test]
fn default_color_walks_the_palette_in_order() {
    assert_eq!(palette().len(), 8);
    for (n, (_, color)) in palette().iter().enumerate() {
        assert_eq!(default_color(n), *color, "n = {n}");
    }
}

#[test]
fn default_color_cycles_after_the_palette_length() {
    assert_eq!(default_color(8), default_color(0));
    assert_eq!(default_color(9), default_color(1));
    assert_eq!(default_color(15), default_color(7));
    assert_eq!(default_color(16), default_color(0));
    assert_ne!(default_color(7), default_color(8));
    assert_eq!(default_color(usize::MAX), palette()[7].1);
}

#[test]
fn default_color_never_repeats_within_a_palette_length() {
    for start in 0..20 {
        let run: Vec<[u8; 3]> = (start..start + 8).map(default_color).collect();
        for i in 0..run.len() {
            for j in (i + 1)..run.len() {
                assert_ne!(run[i], run[j], "start {start}: {i} and {j}");
            }
        }
    }
}

#[test]
fn parse_color_reads_six_hex_digits() {
    assert_eq!(parse_color("#DC3C3C"), Ok([220, 60, 60]));
    assert_eq!(parse_color("#000000"), Ok([0, 0, 0]));
    assert_eq!(parse_color("#FFFFFF"), Ok([255, 255, 255]));
    assert_eq!(parse_color("#010203"), Ok([1, 2, 3]));
    assert_eq!(parse_color("#0a0B0c"), Ok([10, 11, 12]));
}

#[test]
fn parse_color_allows_no_hash_and_surrounding_space() {
    assert_eq!(parse_color("dc3c3c"), Ok([220, 60, 60]));
    assert_eq!(parse_color("  #dc3c3c \t"), Ok([220, 60, 60]));
    assert_eq!(parse_color("\n#FF8000\n"), Ok([255, 128, 0]));
}

#[test]
fn parse_color_refuses_malformed_text() {
    let bad = [
        "",
        "   ",
        "#",
        "#fff",
        "#12345",
        "#1234567",
        "#GG0000",
        "#12 456",
        "##123456",
        "0x123456",
        "#+1+2+3",
        "-1-2-3",
        "#12345é",
        "#ééé",
        "rgb(1,2,3)",
        "red",
        "#12345\u{0}",
    ];
    for text in bad {
        assert!(msg(parse_color(text)).contains("#RRGGBB"), "{text:?}");
    }
}

#[test]
fn format_color_is_upper_case_hex_with_padding() {
    assert_eq!(format_color([220, 60, 60]), "#DC3C3C");
    assert_eq!(format_color([0, 0, 0]), "#000000");
    assert_eq!(format_color([1, 2, 3]), "#010203");
    assert_eq!(format_color([255, 255, 255]), "#FFFFFF");
    assert_eq!(format_color([10, 11, 12]), "#0A0B0C");
}

#[test]
fn format_then_parse_gives_the_colour_back() {
    for (_, color) in palette() {
        assert_eq!(parse_color(&format_color(*color)), Ok(*color));
    }
    for color in [[0, 0, 0], [255, 255, 255], [0, 255, 0], [16, 1, 160]] {
        assert_eq!(parse_color(&format_color(color)), Ok(color));
    }
}
