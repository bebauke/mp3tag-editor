mod id3;

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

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
    #[error("metadata validation failed for {path}: {field}")]
    Validation { path: String, field: &'static str },
    #[error("path has no file name: {path}")]
    InvalidPath { path: String },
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

/// Write metadata through a same-directory temporary file and replace the
/// original only after the temporary result can be read back successfully.
///
/// The low-level [`write`] function remains available for adapters and tests.
/// Application code should use this function so a failed tag write cannot
/// leave a partially updated media file behind.
pub fn write_atomic(
    path: &Path,
    metadata: &TrackMetadata,
    options: WriteOptions,
) -> Result<WriteReport, MetadataError> {
    let path_display = path.display().to_string();
    let file_name = path
        .file_name()
        .ok_or_else(|| MetadataError::InvalidPath {
            path: path_display.clone(),
        })?
        .to_string_lossy();
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let temporary_path = parent.join(format!(
        ".{file_name}.mp3tag-{pid}-{nonce}.tmp",
        pid = std::process::id()
    ));
    let backup_path = parent.join(format!(
        ".{file_name}.mp3tag-{pid}-{nonce}.bak",
        pid = std::process::id()
    ));

    fs::copy(path, &temporary_path).map_err(|source| MetadataError::Io {
        path: path_display.clone(),
        source,
    })?;

    if let Ok(permissions) = fs::metadata(path).map(|metadata| metadata.permissions()) {
        let _ = fs::set_permissions(&temporary_path, permissions);
    }

    let result = (|| {
        id3::write(&temporary_path, metadata, options)?;
        let actual = id3::read(&temporary_path)?;
        validate(&path_display, metadata, &actual)?;

        fs::rename(path, &backup_path).map_err(|source| MetadataError::Io {
            path: path_display.clone(),
            source,
        })?;

        if let Err(source) = fs::rename(&temporary_path, path) {
            let _ = fs::rename(&backup_path, path);
            return Err(MetadataError::Io {
                path: path_display.clone(),
                source,
            });
        }

        let _ = fs::remove_file(&backup_path);
        Ok(WriteReport {
            path: path_display.clone(),
            bytes_written: fs::metadata(path)
                .map_err(|source| MetadataError::Io {
                    path: path_display.clone(),
                    source,
                })?
                .len(),
        })
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary_path);
    }
    result
}

fn validate(
    path: &str,
    expected: &TrackMetadata,
    actual: &TrackMetadata,
) -> Result<(), MetadataError> {
    if expected.title != actual.title {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "title",
        });
    }
    if !expected.artists.is_empty() && expected.artists != actual.artists {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "artists",
        });
    }
    if expected.album != actual.album {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "album",
        });
    }
    if expected.album_artist != actual.album_artist {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "album_artist",
        });
    }
    if expected.composer != actual.composer {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "composer",
        });
    }
    if expected.genre != actual.genre {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "genre",
        });
    }
    if expected.year != actual.year {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "year",
        });
    }
    if expected.track != actual.track {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "track",
        });
    }
    if expected.disc != actual.disc {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "disc",
        });
    }
    if expected.comment != actual.comment {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "comment",
        });
    }
    if expected.copyright != actual.copyright {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "copyright",
        });
    }
    if expected.encoder != actual.encoder {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "encoder",
        });
    }
    if expected.artwork != actual.artwork {
        return Err(MetadataError::Validation {
            path: path.to_owned(),
            field: "artwork",
        });
    }
    Ok(())
}
