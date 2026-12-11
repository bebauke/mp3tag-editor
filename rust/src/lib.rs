//! Rust core for the MP3Tag Editor rewrite.
//!
//! The core deliberately has no UI dependencies. Slint will consume this API
//! in a later milestone, while format adapters remain independently testable.

pub mod actions;
pub mod app;
pub mod artwork;
pub mod library;
pub mod lookup;
pub mod metadata;
pub mod model;
pub mod rename;
pub mod settings;

pub mod ui {
    slint::include_modules!();
}

pub use metadata::{MetadataError, WriteOptions, WriteReport, read, write, write_atomic};
pub use model::{Artwork, ArtworkType, NumberPair, TrackMetadata};
