//! The document model: a piece table over the store's unchanging blocks.
//!
//! - A [`Piece`] is part of one block: `(block, offset, len)`.
//! - A [`Channel`] is an ordered list of pieces plus the running total of their lengths, so the
//!   piece holding frame `f` is a binary search ([`Channel::locate`]).
//! - A [`DocState`] is one `Arc<Channel>` per channel, all the same length, plus the sample rate
//!   and what the source file was. It is cheap to clone, and an edit (task 04) makes a new one that
//!   shares almost everything with the old.
//!
//! Rules: blocks never change, only pieces point into them; frame positions are `u64`
//! everywhere; every sample read goes through one path, [`DocState::read`].

pub mod append;
pub mod edit;
pub mod history;
pub mod newdoc;
pub mod rec_edit;
pub mod span;

mod channel;
mod read;
mod source;
mod state;

pub use channel::{Channel, Piece};
pub use source::{ChunkInfo, Relocated, SourceFormat};
pub use state::{DocError, DocState, rescale_frame};
