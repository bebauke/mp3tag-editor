use std::path::PathBuf;

use crate::metadata::{MetadataError, WriteOptions, WriteReport, read, write_atomic};
use crate::model::{TrackMetadata, parse_number_pair};

/// Application-facing state for one selected file.
///
/// This type is UI-independent so it can be tested without a window backend.
#[derive(Debug, Clone)]
pub struct EditorState {
    pub path: PathBuf,
    pub metadata: TrackMetadata,
    pub dirty: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ExtendedFields {
    pub album_artist: String,
    pub composer: String,
    pub genre: String,
    pub year: String,
    pub track: String,
    pub disc: String,
    pub comment: String,
}

impl EditorState {
    pub fn load(path: impl Into<PathBuf>) -> Result<Self, MetadataError> {
        let path = path.into();
        let metadata = read(&path)?;
        Ok(Self {
            path,
            metadata,
            dirty: false,
        })
    }

    pub fn save(&mut self) -> Result<WriteReport, MetadataError> {
        let report = write_atomic(&self.path, &self.metadata, WriteOptions::id3v24())?;
        self.dirty = false;
        Ok(report)
    }

    pub fn set_common_fields(
        &mut self,
        title: impl Into<String>,
        artist: impl Into<String>,
        album: impl Into<String>,
    ) {
        self.metadata.title = non_empty(title.into());
        self.metadata.artists = non_empty(artist.into()).into_iter().collect();
        self.metadata.album = non_empty(album.into());
        self.dirty = true;
    }

    pub fn set_extended_fields(&mut self, fields: ExtendedFields) {
        self.metadata.album_artist = non_empty(fields.album_artist);
        self.metadata.composer = non_empty(fields.composer);
        self.metadata.genre = split_values(fields.genre);
        self.metadata.year = non_empty(fields.year);
        self.metadata.track = parse_number_pair(&fields.track);
        self.metadata.disc = parse_number_pair(&fields.disc);
        self.metadata.comment = non_empty(fields.comment);
        self.dirty = true;
    }
}

fn non_empty(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

fn split_values(value: String) -> Vec<String> {
    value
        .split(';')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::non_empty;

    #[test]
    fn empty_ui_values_are_not_written_as_empty_tags() {
        assert_eq!(non_empty(String::new()), None);
        assert_eq!(non_empty("Title".into()), Some("Title".into()));
    }
}
