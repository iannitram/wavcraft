//! The Files panel's table: one row per open document, sorted and filtered. This module holds
//! only the data and the rules (sort, filter, the Reveal command), so it is tested without a
//! window; `app.rs` fills the rows and draws them.

mod columns;
mod reveal;
mod row;
#[cfg(test)]
mod tests;
mod view;

pub use columns::{Col, columns_text, load_columns, parse_columns, save_columns};
pub use reveal::{reveal_command, reveal_text};
pub use row::{Line, Row, channel_label};
pub use view::View;
