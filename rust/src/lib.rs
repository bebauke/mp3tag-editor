//! Rust core for the MP3Tag Editor rewrite.
//!
//! The core deliberately has no UI dependencies. Slint will consume this API
//! in a later milestone, while format adapters remain independently testable.

pub mod metadata;
pub mod model;

pub use metadata::{WriteOptions, WriteReport, read, write, write_atomic};
pub use model::{Artwork, ArtworkType, NumberPair, TrackMetadata};
