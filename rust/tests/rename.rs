#[path = "../src/rename.rs"]
mod rename;

use rename::{RenameError, RenameInput, RenameSettings, plan_rename};
use std::path::PathBuf;

fn input(path: &str, title: &str, artist: &str, album: &str, track: u32) -> RenameInput {
    RenameInput {
        path: PathBuf::from(path),
        title: Some(title.into()),
        artist: Some(artist.into()),
        album: Some(album.into()),
        track: Some(track),
    }
}

#[test]
fn expands_all_placeholders_and_keeps_extension() {
    let item = input("music/original.MP3", "L'été", "Björk", "ヴェスパタイン", 7);
    let settings = RenameSettings {
        pattern: "%track% - %artist% - %album% - %title%".into(),
        ..Default::default()
    };
    let plan = plan_rename(&[item], &settings).unwrap();
    assert_eq!(
        plan.operations[0].destination,
        PathBuf::from("music/7 - Björk - ヴェスパタイン - L'été.MP3")
    );
}

#[test]
fn supports_brace_syntax_and_dry_run() {
    let settings = RenameSettings {
        pattern: "{artist} - {title}".into(),
        dry_run: true,
        ..Default::default()
    };
    let plan = plan_rename(&[input("a.flac", "Song", "Artist", "Album", 1)], &settings).unwrap();
    assert!(plan.dry_run);
    assert_eq!(
        plan.operations[0].destination,
        PathBuf::from("Artist - Song.flac")
    );
}

#[test]
fn rejects_windows_invalid_names_and_reserved_names() {
    for pattern in ["CON", "album?", "title.", "AUX.txt", "a/b"] {
        let settings = RenameSettings {
            pattern: pattern.into(),
            ..Default::default()
        };
        let error = plan_rename(&[input("song.mp3", "x", "y", "z", 1)], &settings).unwrap_err();
        assert!(
            matches!(error, RenameError::InvalidName { .. }),
            "{pattern}: {error}"
        );
    }
}

#[test]
fn rejects_empty_and_unknown_placeholders() {
    let empty = RenameSettings {
        pattern: "%title%".into(),
        ..Default::default()
    };
    assert!(matches!(
        plan_rename(&[RenameInput::new("x.mp3")], &empty),
        Err(RenameError::EmptyResult { .. })
    ));
    let unknown = RenameSettings {
        pattern: "%genre%".into(),
        ..Default::default()
    };
    assert!(matches!(
        plan_rename(&[input("x.mp3", "x", "y", "z", 1)], &unknown),
        Err(RenameError::UnknownPlaceholder(_))
    ));
}

#[test]
fn catches_duplicate_and_existing_destinations_case_insensitively() {
    let settings = RenameSettings {
        pattern: "%title%".into(),
        ..Default::default()
    };
    let items = [
        input("a.mp3", "Same", "a", "a", 1),
        input("b.mp3", "Same", "b", "b", 2),
    ];
    assert!(matches!(
        plan_rename(&items, &settings),
        Err(RenameError::DuplicateDestination { .. })
    ));

    let settings = RenameSettings {
        pattern: "%title%".into(),
        existing_paths: vec!["SAME.MP3".into()],
        ..Default::default()
    };
    assert!(matches!(
        plan_rename(&[input("a.mp3", "same", "a", "a", 1)], &settings),
        Err(RenameError::DestinationExists { .. })
    ));
}

#[test]
fn source_destination_overlap_is_allowed_for_a_plan() {
    let settings = RenameSettings {
        pattern: "%title%".into(),
        existing_paths: vec!["a.mp3".into(), "b.mp3".into()],
        ..Default::default()
    };
    let items = [
        input("a.mp3", "b", "a", "a", 1),
        input("b.mp3", "a", "b", "b", 2),
    ];
    assert_eq!(plan_rename(&items, &settings).unwrap().operations.len(), 2);
}
