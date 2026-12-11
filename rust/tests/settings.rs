#[path = "../src/settings.rs"]
mod settings;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use settings::{SETTINGS_VERSION, Settings, Theme, ViewSettings};

#[test]
fn defaults_are_safe_and_current() {
    let settings = Settings::default();

    assert_eq!(settings.version, SETTINGS_VERSION);
    assert_eq!(settings.theme, Theme::System);
    assert!(settings.toolbar_labels);
    assert_eq!(settings.view, ViewSettings::default());
    assert!(settings.filter_bar);
    assert!(!settings.recursive_scan);
    assert!(!settings.show_hidden_files);
    assert!(settings.warn_on_quit);
    assert!(settings.warn_before_save);
    assert_eq!(settings.starting_directory, None);
}

#[test]
fn settings_roundtrip_through_json() {
    let original = Settings {
        theme: Theme::Dark,
        toolbar_labels: false,
        view: ViewSettings {
            show_file_list: true,
            show_tag_editor: false,
            show_cover_art: true,
            show_status_bar: false,
        },
        filter_bar: false,
        recursive_scan: true,
        show_hidden_files: true,
        warn_on_quit: false,
        warn_before_save: false,
        starting_directory: Some(PathBuf::from("music/library")),
        ..Settings::default()
    };

    let json = serde_json::to_string(&original).expect("serialize settings");
    let decoded: Settings = serde_json::from_str(&json).expect("deserialize settings");
    assert_eq!(decoded, original);
}

#[test]
fn unknown_fields_are_ignored_and_unversioned_settings_are_migrated() {
    let json = r#"{
        "theme": "light",
        "filterbar": false,
        "show_file_list": false,
        "future_preference": "ignored"
    }"#;

    let settings: Settings = serde_json::from_str(json).expect("deserialize old settings");
    assert_eq!(settings.version, SETTINGS_VERSION);
    assert_eq!(settings.theme, Theme::Light);
    assert!(!settings.filter_bar);
    assert!(!settings.view.show_file_list);
    assert!(settings.view.show_tag_editor);
}

#[test]
fn settings_persist_to_and_load_from_disk() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("mp3tag-settings-{nonce}.json"));
    let original = Settings {
        theme: Theme::Light,
        recursive_scan: true,
        ..Settings::default()
    };

    original.save_to_path(&path).expect("save settings");
    let loaded = Settings::load_from_path(&path).expect("load settings");
    assert_eq!(loaded, original);
    std::fs::remove_file(path).expect("remove settings");
}
