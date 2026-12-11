use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::metadata::{MetadataError, WriteOptions, read, write_atomic};
use crate::model::{Artwork, TrackMetadata, parse_number_pair};

pub type FileId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    Ready,
    Dirty,
    Saved,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileErrorKind {
    NotFound,
    PermissionDenied,
    Parse,
    UnsupportedFormat,
    Io,
    Validation,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileError {
    pub kind: FileErrorKind,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct LibraryFile {
    pub id: FileId,
    pub path: PathBuf,
    pub metadata: TrackMetadata,
    pub original_metadata: TrackMetadata,
    pub state: FileState,
    pub error: Option<FileError>,
}

impl LibraryFile {
    pub fn has_changes(&self) -> bool {
        self.metadata != self.original_metadata
    }

    fn update_metadata(&mut self, metadata: TrackMetadata) {
        self.metadata = metadata;
        self.state = if self.has_changes() {
            FileState::Dirty
        } else {
            FileState::Ready
        };
        self.error = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Filename,
    Path,
    Format,
    Title,
    Artist,
    Album,
    State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortSpec {
    pub column: SortColumn,
    pub descending: bool,
}

impl Default for SortSpec {
    fn default() -> Self {
        Self {
            column: SortColumn::Filename,
            descending: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetadataField {
    Title,
    Artist,
    Album,
    AlbumArtist,
    Composer,
    Genre,
    Year,
    Track,
    Disc,
    Comment,
}

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("metadata error for {path}: {source}")]
    Metadata {
        path: String,
        #[source]
        source: Box<MetadataError>,
    },
    #[error("unsupported format: {path}")]
    UnsupportedFormat { path: String },
    #[error("file is not loaded: {id}")]
    UnknownFile { id: FileId },
    #[error("Track und Disc müssen eine Nummer oder ein Paar wie 3/12 sein")]
    InvalidNumber,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenFailure {
    pub path: PathBuf,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenReport {
    pub added: Vec<FileId>,
    pub skipped: Vec<PathBuf>,
    pub failed: Vec<OpenFailure>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveReport {
    pub succeeded: Vec<FileId>,
    pub failed: Vec<OpenFailure>,
    pub skipped: Vec<FileId>,
}

/// Session-level state for the file browser and batch editor.
#[derive(Debug, Default)]
pub struct LibraryState {
    next_id: FileId,
    pub root: Option<PathBuf>,
    pub files: BTreeMap<FileId, LibraryFile>,
    pub selection: BTreeSet<FileId>,
    pub active_file: Option<FileId>,
    pub query: String,
    pub sort: SortSpec,
    undo: Vec<EditSnapshot>,
    redo: Vec<EditSnapshot>,
}

#[derive(Debug, Clone)]
struct EditSnapshot {
    before: BTreeMap<FileId, TrackMetadata>,
    after: BTreeMap<FileId, TrackMetadata>,
}

impl LibraryState {
    pub fn open_files(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> OpenReport {
        let mut report = OpenReport::default();
        for path in paths {
            if self.files.values().any(|file| file.path == path) {
                report.skipped.push(path);
                continue;
            }
            if !is_supported(&path) {
                report.failed.push(OpenFailure {
                    path,
                    message: "Format wird derzeit nicht unterstützt".to_owned(),
                });
                continue;
            }

            match read(&path) {
                Ok(metadata) => {
                    let id = self.next_id();
                    self.files.insert(
                        id,
                        LibraryFile {
                            id,
                            path,
                            original_metadata: metadata.clone(),
                            metadata,
                            state: FileState::Ready,
                            error: None,
                        },
                    );
                    self.selection.insert(id);
                    self.active_file = Some(id);
                    report.added.push(id);
                }
                Err(error) => report.failed.push(OpenFailure {
                    path,
                    message: error.to_string(),
                }),
            }
        }
        report
    }

    pub fn open_folder(&mut self, root: impl Into<PathBuf>, recursive: bool) -> OpenReport {
        self.scan_folder(root, recursive, true)
    }

    pub fn scan_folder(
        &mut self,
        root: impl Into<PathBuf>,
        recursive: bool,
        show_hidden: bool,
    ) -> OpenReport {
        let root = root.into();
        self.root = Some(root.clone());
        let mut paths = Vec::new();
        let mut failures = Vec::new();
        collect_audio_files(&root, recursive, show_hidden, &mut paths, &mut failures);
        paths.sort();
        let mut report = self.open_files(paths);
        report.failed.extend(failures);
        report
    }

    pub fn visible_ids(&self) -> Vec<FileId> {
        let query = self.query.trim().to_lowercase();
        let mut ids: Vec<_> = self
            .files
            .values()
            .filter(|file| {
                query.is_empty()
                    || file.path.to_string_lossy().to_lowercase().contains(&query)
                    || file
                        .metadata
                        .title
                        .as_deref()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&query)
                    || file
                        .metadata
                        .artists
                        .iter()
                        .any(|artist| artist.to_lowercase().contains(&query))
            })
            .map(|file| file.id)
            .collect();

        ids.sort_by(|left, right| {
            let a = &self.files[left];
            let b = &self.files[right];
            let ordering = match self.sort.column {
                SortColumn::Filename => filename(&a.path).cmp(filename(&b.path)),
                SortColumn::Path => a.path.cmp(&b.path),
                SortColumn::Format => extension(&a.path).cmp(extension(&b.path)),
                SortColumn::Title => text(&a.metadata.title).cmp(text(&b.metadata.title)),
                SortColumn::Artist => text(&a.metadata.artists.first().cloned())
                    .cmp(text(&b.metadata.artists.first().cloned())),
                SortColumn::Album => text(&a.metadata.album).cmp(text(&b.metadata.album)),
                SortColumn::State => format!("{:?}", a.state).cmp(&format!("{:?}", b.state)),
            };
            if self.sort.descending {
                ordering.reverse()
            } else {
                ordering
            }
        });
        ids
    }

    pub fn select(&mut self, id: FileId, selected: bool) -> Result<(), LibraryError> {
        if !self.files.contains_key(&id) {
            return Err(LibraryError::UnknownFile { id });
        }
        if selected {
            self.selection.insert(id);
        } else {
            self.selection.remove(&id);
        }
        self.active_file = Some(id);
        Ok(())
    }

    pub fn select_all_visible(&mut self) {
        self.selection.extend(self.visible_ids());
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
        self.active_file = None;
    }

    pub fn edit_selected(
        &mut self,
        field: MetadataField,
        value: &str,
    ) -> Result<usize, LibraryError> {
        let updates = self
            .selection
            .iter()
            .map(|&id| {
                self.edited_metadata(id, &[(field, value)])
                    .map(|metadata| (id, metadata))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self.apply_edits(updates))
    }

    pub fn edit_file(
        &mut self,
        id: FileId,
        fields: &[(MetadataField, &str)],
    ) -> Result<usize, LibraryError> {
        let metadata = self.edited_metadata(id, fields)?;
        Ok(self.apply_edits(vec![(id, metadata)]))
    }

    pub fn edit_artwork(
        &mut self,
        id: FileId,
        artwork: Vec<Artwork>,
    ) -> Result<usize, LibraryError> {
        let file = self
            .files
            .get(&id)
            .ok_or(LibraryError::UnknownFile { id })?;
        let mut metadata = file.metadata.clone();
        metadata.artwork = artwork;
        Ok(self.apply_edits(vec![(id, metadata)]))
    }

    fn edited_metadata(
        &self,
        id: FileId,
        fields: &[(MetadataField, &str)],
    ) -> Result<TrackMetadata, LibraryError> {
        let file = self
            .files
            .get(&id)
            .ok_or(LibraryError::UnknownFile { id })?;
        let mut metadata = file.metadata.clone();
        for &(field, value) in fields {
            if matches!(field, MetadataField::Track | MetadataField::Disc)
                && !value.trim().is_empty()
                && (parse_number_pair(value).is_none()
                    || value
                        .split_once('/')
                        .is_some_and(|(_, total)| total.trim().parse::<u32>().is_err()))
            {
                return Err(LibraryError::InvalidNumber);
            }
            set_field(&mut metadata, field, value);
        }
        Ok(metadata)
    }

    fn apply_edits(&mut self, updates: Vec<(FileId, TrackMetadata)>) -> usize {
        let mut snapshot = EditSnapshot {
            before: BTreeMap::new(),
            after: BTreeMap::new(),
        };
        for (id, metadata) in updates {
            let file = self.files.get_mut(&id).expect("edit targets a loaded file");
            if file.metadata != metadata {
                snapshot.before.insert(id, file.metadata.clone());
                snapshot.after.insert(id, metadata.clone());
                file.update_metadata(metadata);
            }
        }
        let count = snapshot.before.len();
        if count > 0 {
            self.undo.push(snapshot);
            self.redo.clear();
        }
        count
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> usize {
        let Some(snapshot) = self.undo.pop() else {
            return 0;
        };
        let count = snapshot.before.len();
        apply_snapshot(self, &snapshot.before);
        self.redo.push(snapshot);
        count
    }

    pub fn redo(&mut self) -> usize {
        let Some(snapshot) = self.redo.pop() else {
            return 0;
        };
        let count = snapshot.after.len();
        apply_snapshot(self, &snapshot.after);
        self.undo.push(snapshot);
        count
    }

    pub fn save_selected(&mut self) -> SaveReport {
        let ids: Vec<_> = self.selection.iter().copied().collect();
        self.save_ids(ids)
    }

    pub fn save_all(&mut self) -> SaveReport {
        let ids: Vec<_> = self
            .files
            .values()
            .filter(|file| file.has_changes())
            .map(|file| file.id)
            .collect();
        self.save_ids(ids)
    }

    fn save_ids(&mut self, ids: Vec<FileId>) -> SaveReport {
        let mut report = SaveReport::default();
        for id in ids {
            let Some(file) = self.files.get_mut(&id) else {
                report.skipped.push(id);
                continue;
            };
            if !file.has_changes() {
                report.skipped.push(id);
                continue;
            }
            match write_atomic(&file.path, &file.metadata, WriteOptions::id3v24()) {
                Ok(_) => {
                    file.original_metadata = file.metadata.clone();
                    file.state = FileState::Saved;
                    file.error = None;
                    report.succeeded.push(id);
                }
                Err(error) => {
                    let library_error = LibraryError::Metadata {
                        path: file.path.display().to_string(),
                        source: Box::new(error),
                    };
                    file.state = FileState::Error;
                    file.error = Some(FileError {
                        kind: FileErrorKind::from_error(&library_error),
                        message: library_error.to_string(),
                    });
                    report.failed.push(OpenFailure {
                        path: file.path.clone(),
                        message: library_error.to_string(),
                    });
                }
            }
        }
        report
    }

    fn next_id(&mut self) -> FileId {
        self.next_id += 1;
        self.next_id
    }
}

fn apply_snapshot(state: &mut LibraryState, snapshot: &BTreeMap<FileId, TrackMetadata>) {
    for (id, metadata) in snapshot {
        if let Some(file) = state.files.get_mut(id) {
            file.update_metadata(metadata.clone());
        }
    }
}

impl FileErrorKind {
    fn from_error(error: &LibraryError) -> Self {
        match error {
            LibraryError::UnsupportedFormat { .. } => Self::UnsupportedFormat,
            LibraryError::Metadata { source, .. } => match source.as_ref() {
                MetadataError::Validation { .. } => Self::Validation,
                MetadataError::Io { source, .. }
                    if source.kind() == std::io::ErrorKind::NotFound =>
                {
                    Self::NotFound
                }
                MetadataError::Io { source, .. }
                    if source.kind() == std::io::ErrorKind::PermissionDenied =>
                {
                    Self::PermissionDenied
                }
                MetadataError::Io { .. } => Self::Io,
                MetadataError::Id3 { .. } => Self::Parse,
                MetadataError::InvalidPath { .. } => Self::Io,
            },
            LibraryError::UnknownFile { .. } => Self::Unknown,
            LibraryError::InvalidNumber => Self::Validation,
        }
    }
}

fn set_field(metadata: &mut TrackMetadata, field: MetadataField, value: &str) {
    match field {
        MetadataField::Title => metadata.title = non_empty(value),
        MetadataField::Artist => metadata.artists = split_values(value),
        MetadataField::Album => metadata.album = non_empty(value),
        MetadataField::AlbumArtist => metadata.album_artist = non_empty(value),
        MetadataField::Composer => metadata.composer = non_empty(value),
        MetadataField::Genre => metadata.genre = split_values(value),
        MetadataField::Year => metadata.year = non_empty(value),
        MetadataField::Track => metadata.track = parse_number_pair(value),
        MetadataField::Disc => metadata.disc = parse_number_pair(value),
        MetadataField::Comment => metadata.comment = non_empty(value),
    }
}

fn collect_audio_files(
    root: &Path,
    recursive: bool,
    show_hidden: bool,
    result: &mut Vec<PathBuf>,
    failures: &mut Vec<OpenFailure>,
) {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) => {
            failures.push(OpenFailure {
                path: root.to_owned(),
                message: error.to_string(),
            });
            return;
        }
    };
    for entry in entries {
        let item = entry.and_then(|entry| Ok((entry.path(), fs::symlink_metadata(entry.path())?)));
        let (path, metadata) = match item {
            Ok(item) => item,
            Err(error) => {
                failures.push(OpenFailure {
                    path: root.to_owned(),
                    message: error.to_string(),
                });
                continue;
            }
        };
        #[cfg(windows)]
        let (hidden, link) = {
            use std::os::windows::fs::MetadataExt;
            let attributes = metadata.file_attributes();
            (attributes & 2 != 0, attributes & 0x400 != 0)
        };
        #[cfg(not(windows))]
        let (hidden, link) = (false, metadata.file_type().is_symlink());
        if link || (!show_hidden && (hidden || filename(&path).starts_with('.'))) {
            continue;
        }
        if metadata.is_dir() && recursive {
            collect_audio_files(&path, true, show_hidden, result, failures);
        } else if metadata.is_file() && is_supported(&path) {
            result.push(path);
        }
    }
}

fn is_supported(path: &Path) -> bool {
    matches!(extension(path).to_ascii_lowercase().as_str(), "mp3")
}

fn extension(path: &Path) -> &str {
    path.extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
}

fn filename(path: &Path) -> &str {
    path.file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
}

fn text(value: &Option<String>) -> &str {
    value.as_deref().unwrap_or_default()
}

fn non_empty(value: &str) -> Option<String> {
    (!value.trim().is_empty()).then(|| value.trim().to_owned())
}

fn split_values(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{FileState, LibraryState, MetadataField, SortColumn, SortSpec};
    use crate::model::TrackMetadata;

    #[test]
    fn selection_edit_marks_all_selected_files_dirty() {
        let mut library = LibraryState::default();
        library.files.insert(
            1,
            super::LibraryFile {
                id: 1,
                path: "one.mp3".into(),
                metadata: TrackMetadata::default(),
                original_metadata: TrackMetadata::default(),
                state: FileState::Ready,
                error: None,
            },
        );
        library.files.insert(
            2,
            super::LibraryFile {
                id: 2,
                path: "two.mp3".into(),
                metadata: TrackMetadata::default(),
                original_metadata: TrackMetadata::default(),
                state: FileState::Ready,
                error: None,
            },
        );
        library.selection.extend([1, 2]);

        assert_eq!(
            library
                .edit_selected(MetadataField::Title, "Shared")
                .unwrap(),
            2
        );
        assert!(
            library
                .files
                .values()
                .all(|file| file.state == FileState::Dirty)
        );
        assert!(
            library
                .files
                .values()
                .all(|file| file.metadata.title.as_deref() == Some("Shared"))
        );
    }

    #[test]
    fn filter_and_sort_do_not_change_selection() {
        let library = LibraryState {
            query: "album".into(),
            sort: SortSpec {
                column: SortColumn::Title,
                descending: true,
            },
            ..LibraryState::default()
        };
        let mut library = library;
        library.selection.insert(42);
        assert_eq!(library.selection.len(), 1);
    }

    #[test]
    fn batch_edit_undoes_and_redoes_by_file_id() {
        let mut library = LibraryState::default();
        library.files.insert(
            7,
            super::LibraryFile {
                id: 7,
                path: "track.mp3".into(),
                metadata: TrackMetadata::default(),
                original_metadata: TrackMetadata::default(),
                state: FileState::Ready,
                error: None,
            },
        );
        library.selection.insert(7);
        library.edit_selected(MetadataField::Title, "New").unwrap();
        assert!(library.can_undo());
        assert_eq!(library.undo(), 1);
        assert_eq!(library.files[&7].metadata.title, None);
        assert!(!library.files[&7].has_changes());
        assert_eq!(library.redo(), 1);
        assert_eq!(library.files[&7].metadata.title.as_deref(), Some("New"));
    }

    #[test]
    fn editor_changes_are_grouped_without_clobbering_batch_selection() {
        let mut library = LibraryState::default();
        for id in [1, 2] {
            library.files.insert(
                id,
                super::LibraryFile {
                    id,
                    path: format!("{id}.mp3").into(),
                    metadata: TrackMetadata::default(),
                    original_metadata: TrackMetadata::default(),
                    state: FileState::Ready,
                    error: None,
                },
            );
            library.selection.insert(id);
        }
        let invalid = [
            (MetadataField::Title, "Test"),
            (MetadataField::Track, "1/invalid"),
        ];
        assert!(library.edit_file(1, &invalid).is_err());
        assert!(!library.files[&1].has_changes());
        assert!(!library.can_undo());

        let valid = [
            (MetadataField::Title, "Test"),
            (MetadataField::Track, "1/12"),
        ];
        assert_eq!(library.edit_file(1, &valid).unwrap(), 1);
        assert_eq!(library.selection.len(), 2);
        assert!(library.files[&1].has_changes());
        assert!(!library.files[&2].has_changes());
        assert_eq!(library.undo(), 1);
        assert!(!library.files[&1].has_changes());
        assert!(!library.can_undo());
    }
}
