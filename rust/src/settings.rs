//! Persistent application preferences.
//!
//! Settings are deliberately independent of the UI.  The `version` field is
//! part of the on-disk format and allows new defaults to be introduced
//! without making old preference files unusable.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

/// Version of the current serialized settings format.
pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("settings I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("settings JSON is invalid: {0}")]
    Json(#[from] serde_json::Error),
}

/// Application color scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// Visibility preferences for the main editor panes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewSettings {
    pub show_file_list: bool,
    pub show_tag_editor: bool,
    pub show_cover_art: bool,
    pub show_status_bar: bool,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            show_file_list: true,
            show_tag_editor: true,
            show_cover_art: true,
            show_status_bar: true,
        }
    }
}

/// User preferences persisted as JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Settings {
    pub version: u32,
    pub theme: Theme,
    pub toolbar_labels: bool,
    pub view: ViewSettings,
    pub filter_bar: bool,
    pub recursive_scan: bool,
    pub show_hidden_files: bool,
    pub warn_on_quit: bool,
    pub warn_before_save: bool,
    pub starting_directory: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            theme: Theme::default(),
            toolbar_labels: true,
            view: ViewSettings::default(),
            filter_bar: true,
            recursive_scan: false,
            show_hidden_files: false,
            warn_on_quit: true,
            warn_before_save: true,
            starting_directory: None,
        }
    }
}

impl Settings {
    pub fn load_from_path(path: &Path) -> Result<Self, SettingsError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let contents = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&contents)?)
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), SettingsError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let contents = serde_json::to_string_pretty(self)?;
        std::fs::write(path, contents)?;
        Ok(())
    }

    /// Upgrade settings loaded from an older format to the current format.
    ///
    /// Version zero is the implicit version used by early, unversioned
    /// preference files.  All fields not present there retain the current
    /// defaults.
    pub fn migrate(mut self) -> Self {
        if self.version < SETTINGS_VERSION {
            self.version = SETTINGS_VERSION;
        }
        self
    }
}

#[derive(Deserialize)]
#[serde(default)]
struct SettingsFile {
    version: u32,
    theme: Theme,
    toolbar_labels: bool,
    view: Option<ViewSettings>,
    filter_bar: bool,
    recursive_scan: bool,
    show_hidden_files: bool,
    warn_on_quit: bool,
    warn_before_save: bool,
    starting_directory: Option<PathBuf>,
    // These aliases were used by the unversioned prototype format.
    #[serde(alias = "show_toolbar_labels")]
    legacy_toolbar_labels: Option<bool>,
    #[serde(alias = "filterbar")]
    legacy_filter_bar: Option<bool>,
    #[serde(alias = "recursive")]
    legacy_recursive_scan: Option<bool>,
    #[serde(alias = "hidden_files")]
    legacy_show_hidden_files: Option<bool>,
    #[serde(alias = "warn_quit")]
    legacy_warn_on_quit: Option<bool>,
    #[serde(alias = "warn_save")]
    legacy_warn_before_save: Option<bool>,
    show_file_list: Option<bool>,
    show_tag_editor: Option<bool>,
    show_cover_art: Option<bool>,
    show_status_bar: Option<bool>,
}

impl Default for SettingsFile {
    fn default() -> Self {
        let defaults = Settings::default();
        Self {
            version: 0,
            theme: defaults.theme,
            toolbar_labels: defaults.toolbar_labels,
            view: Some(defaults.view),
            filter_bar: defaults.filter_bar,
            recursive_scan: defaults.recursive_scan,
            show_hidden_files: defaults.show_hidden_files,
            warn_on_quit: defaults.warn_on_quit,
            warn_before_save: defaults.warn_before_save,
            starting_directory: defaults.starting_directory,
            legacy_toolbar_labels: None,
            legacy_filter_bar: None,
            legacy_recursive_scan: None,
            legacy_show_hidden_files: None,
            legacy_warn_on_quit: None,
            legacy_warn_before_save: None,
            show_file_list: None,
            show_tag_editor: None,
            show_cover_art: None,
            show_status_bar: None,
        }
    }
}

impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let file = SettingsFile::deserialize(deserializer)?;
        let mut view = file.view.unwrap_or_default();
        if let Some(value) = file.show_file_list {
            view.show_file_list = value;
        }
        if let Some(value) = file.show_tag_editor {
            view.show_tag_editor = value;
        }
        if let Some(value) = file.show_cover_art {
            view.show_cover_art = value;
        }
        if let Some(value) = file.show_status_bar {
            view.show_status_bar = value;
        }

        Ok(Self {
            version: file.version,
            theme: file.theme,
            toolbar_labels: file.legacy_toolbar_labels.unwrap_or(file.toolbar_labels),
            view,
            filter_bar: file.legacy_filter_bar.unwrap_or(file.filter_bar),
            recursive_scan: file.legacy_recursive_scan.unwrap_or(file.recursive_scan),
            show_hidden_files: file
                .legacy_show_hidden_files
                .unwrap_or(file.show_hidden_files),
            warn_on_quit: file.legacy_warn_on_quit.unwrap_or(file.warn_on_quit),
            warn_before_save: file
                .legacy_warn_before_save
                .unwrap_or(file.warn_before_save),
            starting_directory: file.starting_directory,
        }
        .migrate())
    }
}
