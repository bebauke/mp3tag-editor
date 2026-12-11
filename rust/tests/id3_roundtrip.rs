use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use mp3tag_core::{
    Artwork, ArtworkType, NumberPair, TrackMetadata, WriteOptions, read, write, write_atomic,
};

fn temporary_fixture() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock before Unix epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("mp3tag-core-{nonce}.mp3"))
}

#[test]
fn id3_metadata_roundtrips_through_the_domain_model() {
    let path = temporary_fixture();
    let mut file = File::create(&path).expect("create fixture");
    file.write_all(b"not-a-real-audio-stream")
        .expect("write fixture payload");

    let original = TrackMetadata {
        title: Some("Über den Wolken".into()),
        artists: vec!["Die Gruppe".into()],
        album: Some("Album".into()),
        album_artist: Some("Album Artist".into()),
        composer: Some("Composer".into()),
        genre: vec!["Rock".into()],
        year: Some("2026".into()),
        track: Some(NumberPair::new(3, Some(12))),
        disc: Some(NumberPair::new(1, Some(2))),
        comment: Some("review".into()),
        copyright: Some("Copyright".into()),
        encoder: Some("encoder".into()),
        custom: Default::default(),
        artwork: vec![Artwork {
            mime_type: "image/png".into(),
            picture_type: ArtworkType::FrontCover,
            description: "front".into(),
            data: vec![0, 1, 2, 3],
        }],
    };

    write(&path, &original, WriteOptions::id3v24()).expect("write ID3 tag");
    let actual = read(&path).expect("read ID3 tag");

    assert_eq!(actual.title, original.title);
    assert_eq!(actual.artists, original.artists);
    assert_eq!(actual.album, original.album);
    assert_eq!(actual.album_artist, original.album_artist);
    assert_eq!(actual.composer, original.composer);
    assert_eq!(actual.genre, original.genre);
    assert_eq!(actual.year, original.year);
    assert_eq!(actual.track, original.track);
    assert_eq!(actual.disc, original.disc);
    assert_eq!(actual.comment, original.comment);
    assert_eq!(actual.copyright, original.copyright);
    assert_eq!(actual.encoder, original.encoder);
    assert_eq!(actual.artwork, original.artwork);

    fs::remove_file(path).expect("remove fixture");
}

#[test]
fn atomic_write_replaces_only_after_validation() {
    let path = temporary_fixture();
    let mut file = File::create(&path).expect("create fixture");
    file.write_all(b"not-a-real-audio-stream")
        .expect("write fixture payload");

    let metadata = TrackMetadata {
        title: Some("Atomic".into()),
        ..TrackMetadata::default()
    };

    write_atomic(&path, &metadata, WriteOptions::id3v24()).expect("atomic write");
    assert_eq!(read(&path).expect("read result").title, metadata.title);

    fs::remove_file(path).expect("remove fixture");
}

#[test]
fn empty_fields_are_removed_instead_of_left_behind() {
    let path = temporary_fixture();
    let mut file = File::create(&path).expect("create fixture");
    file.write_all(b"not-a-real-audio-stream")
        .expect("write fixture payload");

    let initial = TrackMetadata {
        title: Some("Before".into()),
        album: Some("Remove me".into()),
        ..TrackMetadata::default()
    };
    write(&path, &initial, WriteOptions::id3v24()).expect("write initial tag");

    let replacement = TrackMetadata {
        title: Some("After".into()),
        ..TrackMetadata::default()
    };
    write_atomic(&path, &replacement, WriteOptions::id3v24()).expect("clear album");
    let actual = read(&path).expect("read result");
    assert_eq!(actual.title, replacement.title);
    assert_eq!(actual.album, None);

    fs::remove_file(path).expect("remove fixture");
}
