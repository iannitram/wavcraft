//! The third-party notices shown under Help › About (A346). The text is
//! `THIRD-PARTY-NOTICES.txt` at the repository root, made by `tools/notices.py --write` from
//! Cargo.lock, and compiled into the program so it travels with every binary.

mod text;

pub use text::TEXT;

#[cfg(test)]
mod unit_tests;
