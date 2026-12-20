//! ISRC, EAN-13, and UPC-A validators.
//!
//! ISRC format: CC-XXX-YY-NNNNN (12 characters without dashes)
//! EAN-13 format: 13 digits with valid check digit
//! UPC-A format: 12 digits with valid check digit

mod ean13;
mod isrc;
#[cfg(test)]
mod tests;
mod upc_a;

pub use ean13::{ean13_check_digit, is_valid_ean13};
pub use isrc::{is_valid_isrc, normalize_isrc};
pub use upc_a::{is_valid_upc_a, upc_a_check_digit};
