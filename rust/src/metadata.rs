mod id3;

use std::path::Path;

use thiserror::Error;

use crate::model::TrackMetadata;

pub use id3::read;

#[derive(Debug, Error)]
pub enum MetadataError {
    #[error("I/O error for {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("ID3 error for {path}: {source}")]
    Id3 {
        path: String,
        #[source]
        source: ::id3::Error,
    },
}

#[derive(Debug, Clone, Copy, Default)]
pub struct WriteOptions {
    /// ID3 version used for newly written or rewritten tags.
    pub version: ::id3::Version,
}

impl WriteOptions {
    pub const fn id3v24() -> Self {
        Self {
            version: ::id3::Version::Id3v24,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteReport {
    pub path: String,
    pub bytes_written: u64,
}

/// Write metadata through the format adapter.
pub fn write(
    path: &Path,
    metadata: &TrackMetadata,
    options: WriteOptions,
) -> Result<WriteReport, MetadataError> {
    id3::write(path, metadata, options)
}
