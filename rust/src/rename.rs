//! Safe, side-effect-free planning for metadata based file renames.
//!
//! This module deliberately does not create, remove, or rename files.  The
//! caller supplies the paths currently occupied by files and receives a
//! validated list of intended moves.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenameSettings {
    /// File-name pattern. `%title%`, `%artist%`, `%album%`, and `%track%`
    /// (and their `{title}` counterparts) are supported.
    pub pattern: String,
    /// Carried into the plan for the eventual executor. Planning is identical
    /// in both modes and never performs I/O.
    pub dry_run: bool,
    /// Paths known to be occupied when the plan is made.
    pub existing_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameInput {
    pub path: PathBuf,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track: Option<u32>,
}

impl RenameInput {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            title: None,
            artist: None,
            album: None,
            track: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameOperation {
    pub source: PathBuf,
    pub destination: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamePlan {
    pub operations: Vec<RenameOperation>,
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameError {
    EmptyPattern,
    InvalidSource { path: PathBuf, reason: &'static str },
    InvalidName { path: PathBuf, reason: &'static str },
    UnknownPlaceholder(String),
    EmptyResult { source: PathBuf },
    DuplicateDestination { destination: PathBuf },
    DestinationExists { destination: PathBuf },
}

impl fmt::Display for RenameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPattern => write!(f, "rename pattern is empty"),
            Self::InvalidSource { path, reason } => {
                write!(f, "invalid source {}: {reason}", path.display())
            }
            Self::InvalidName { path, reason } => {
                write!(f, "invalid destination {}: {reason}", path.display())
            }
            Self::UnknownPlaceholder(name) => write!(f, "unknown placeholder {name}"),
            Self::EmptyResult { source } => {
                write!(f, "pattern produces an empty name for {}", source.display())
            }
            Self::DuplicateDestination { destination } => {
                write!(f, "duplicate destination {}", destination.display())
            }
            Self::DestinationExists { destination } => {
                write!(f, "destination already exists {}", destination.display())
            }
        }
    }
}

impl std::error::Error for RenameError {}

/// Render and validate all requested moves. No file-system operation is made.
pub fn plan_rename(
    inputs: &[RenameInput],
    settings: &RenameSettings,
) -> Result<RenamePlan, RenameError> {
    if settings.pattern.trim().is_empty() {
        return Err(RenameError::EmptyPattern);
    }

    let occupied: HashSet<String> = settings
        .existing_paths
        .iter()
        .map(|path| normalized(path))
        .collect();
    let sources: HashSet<String> = inputs.iter().map(|item| normalized(&item.path)).collect();
    let mut destinations = HashMap::<String, PathBuf>::new();
    let mut operations = Vec::with_capacity(inputs.len());

    for item in inputs {
        validate_source(&item.path)?;
        let rendered = render(&settings.pattern, item)?;
        if rendered.is_empty() {
            return Err(RenameError::EmptyResult {
                source: item.path.clone(),
            });
        }
        let file_name = validate_name(&rendered, &item.path)?;
        let extension = item.path.extension().and_then(|ext| ext.to_str());
        let final_name = match extension {
            Some(ext) if !ext.is_empty() => format!("{file_name}.{ext}"),
            _ => file_name,
        };
        let destination = item
            .path
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join(final_name);
        let key = normalized(&destination);

        if destinations.contains_key(&key) {
            return Err(RenameError::DuplicateDestination { destination });
        }
        // A destination occupied by one of the files being moved is safe:
        // the complete plan can be executed by a later, cycle-aware executor.
        if occupied.contains(&key) && !sources.contains(&key) {
            return Err(RenameError::DestinationExists { destination });
        }
        destinations.insert(key, destination.clone());
        operations.push(RenameOperation {
            source: item.path.clone(),
            destination,
        });
    }

    Ok(RenamePlan {
        operations,
        dry_run: settings.dry_run,
    })
}

fn render(pattern: &str, item: &RenameInput) -> Result<String, RenameError> {
    validate_placeholders(pattern)?;
    let track = item.track.map(|n| n.to_string());
    let values = [
        ("title", item.title.as_deref().unwrap_or("")),
        ("artist", item.artist.as_deref().unwrap_or("")),
        ("album", item.album.as_deref().unwrap_or("")),
        ("track", track.as_deref().unwrap_or("")),
    ];
    let mut output = pattern.to_owned();
    for (name, value) in values {
        output = output.replace(&format!("%{name}%"), value);
        output = output.replace(&format!("{{{name}}}"), value);
    }
    Ok(output)
}

fn validate_placeholders(pattern: &str) -> Result<(), RenameError> {
    let names = ["title", "artist", "album", "track"];
    let mut percent_parts = pattern.split('%');
    let _ = percent_parts.next();
    for (index, token) in percent_parts.enumerate() {
        if index % 2 == 0 && !names.contains(&token) {
            return Err(RenameError::UnknownPlaceholder(token.to_owned()));
        }
    }
    let mut rest = pattern;
    while let Some(start) = rest.find('{') {
        rest = &rest[start + 1..];
        let Some(end) = rest.find('}') else {
            return Err(RenameError::UnknownPlaceholder(rest.to_owned()));
        };
        let token = &rest[..end];
        if !names.contains(&token) {
            return Err(RenameError::UnknownPlaceholder(token.to_owned()));
        }
        rest = &rest[end + 1..];
    }
    Ok(())
}

fn validate_source(path: &Path) -> Result<(), RenameError> {
    if path.file_name().is_none() {
        return Err(RenameError::InvalidSource {
            path: path.to_owned(),
            reason: "path has no file name",
        });
    }
    Ok(())
}

fn validate_name(name: &str, source: &Path) -> Result<String, RenameError> {
    if name == "." || name == ".." {
        return Err(RenameError::InvalidName {
            path: source.to_owned(),
            reason: "dot names are not valid",
        });
    }
    if name
        .chars()
        .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
    {
        return Err(RenameError::InvalidName {
            path: source.to_owned(),
            reason: "contains a Windows-invalid character",
        });
    }
    if name.ends_with(' ') || name.ends_with('.') {
        return Err(RenameError::InvalidName {
            path: source.to_owned(),
            reason: "may not end in a space or dot",
        });
    }
    let stem = name.split('.').next().unwrap_or(name);
    let upper = stem.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        return Err(RenameError::InvalidName {
            path: source.to_owned(),
            reason: "Windows-reserved device name",
        });
    }
    Ok(name.to_owned())
}

fn normalized(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase()
}
