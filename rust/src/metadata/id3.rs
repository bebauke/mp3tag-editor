use std::path::Path;

use id3::frame::{Comment, Picture, PictureType};
use id3::{Tag, TagLike};

use crate::model::{Artwork, ArtworkType, NumberPair, TrackMetadata};

use super::{MetadataError, WriteOptions, WriteReport};

pub fn read(path: &Path) -> Result<TrackMetadata, MetadataError> {
    let path_display = path.display().to_string();
    let tag = Tag::read_from_path(path).map_err(|source| MetadataError::Id3 {
        path: path_display,
        source,
    })?;

    let mut metadata = TrackMetadata {
        title: tag.title().map(str::to_owned),
        artists: tag.artist().into_iter().map(str::to_owned).collect(),
        album: tag.album().map(str::to_owned),
        album_artist: tag.album_artist().map(str::to_owned),
        composer: text(&tag, "TCOM").map(str::to_owned),
        genre: tag.genre().into_iter().map(str::to_owned).collect(),
        year: tag.year().map(|year| year.to_string()),
        track: pair(tag.track(), tag.total_tracks()),
        disc: pair(tag.disc(), tag.total_discs()),
        comment: tag.comments().next().map(|comment| comment.text.clone()),
        copyright: text(&tag, "TCOP").map(str::to_owned),
        encoder: text(&tag, "TENC").map(str::to_owned),
        ..TrackMetadata::default()
    };

    metadata.artwork = tag
        .pictures()
        .map(|picture| Artwork {
            mime_type: picture.mime_type.clone(),
            picture_type: from_picture_type(picture.picture_type),
            description: picture.description.clone(),
            data: picture.data.clone(),
        })
        .collect();

    Ok(metadata)
}

pub fn write(
    path: &Path,
    metadata: &TrackMetadata,
    options: WriteOptions,
) -> Result<WriteReport, MetadataError> {
    let path_display = path.display().to_string();
    let mut tag = match Tag::read_from_path(path) {
        Ok(tag) => tag,
        Err(_) => Tag::new(),
    };

    if let Some(value) = &metadata.title {
        tag.set_title(value);
    }
    if !metadata.artists.is_empty() {
        tag.set_artist(metadata.artists.join("; "));
    }
    if let Some(value) = &metadata.album {
        tag.set_album(value);
    }
    if let Some(value) = &metadata.album_artist {
        tag.set_album_artist(value);
    }
    if let Some(value) = &metadata.composer {
        tag.set_text("TCOM", value);
    }
    if !metadata.genre.is_empty() {
        tag.set_genre(metadata.genre.join("; "));
    }
    if let Some(value) = &metadata.year
        && let Ok(year) = value.parse::<i32>()
    {
        tag.set_year(year);
    }
    if let Some(pair) = &metadata.track {
        set_pair(&mut tag, pair, true);
    }
    if let Some(pair) = &metadata.disc {
        set_pair(&mut tag, pair, false);
    }
    if let Some(value) = &metadata.comment {
        tag.remove("COMM");
        tag.add_frame(Comment {
            lang: "eng".to_owned(),
            description: String::new(),
            text: value.clone(),
        });
    }
    if let Some(value) = &metadata.copyright {
        tag.set_text("TCOP", value);
    }
    if let Some(value) = &metadata.encoder {
        tag.set_text("TENC", value);
    }

    // Replacing pictures is explicit and keeps the operation deterministic.
    tag.remove_all_pictures();
    for artwork in &metadata.artwork {
        tag.add_frame(Picture {
            mime_type: artwork.mime_type.clone(),
            picture_type: to_picture_type(&artwork.picture_type),
            description: artwork.description.clone(),
            data: artwork.data.clone(),
        });
    }

    tag.write_to_path(path, options.version)
        .map_err(|source| MetadataError::Id3 {
            path: path_display.clone(),
            source,
        })?;

    let bytes_written = std::fs::metadata(path)
        .map_err(|source| MetadataError::Io {
            path: path_display.clone(),
            source,
        })?
        .len();

    Ok(WriteReport {
        path: path_display,
        bytes_written,
    })
}

fn pair(number: Option<u32>, total: Option<u32>) -> Option<NumberPair> {
    number.map(|number| NumberPair { number, total })
}

fn set_pair(tag: &mut Tag, pair: &NumberPair, track: bool) {
    let id = if track { "TRCK" } else { "TPOS" };
    let value = match pair.total {
        Some(total) => format!("{}/{}", pair.number, total),
        None => pair.number.to_string(),
    };

    tag.set_text(id, value);
}

fn from_picture_type(value: PictureType) -> ArtworkType {
    match value {
        PictureType::Other => ArtworkType::Other,
        PictureType::Icon => ArtworkType::Icon,
        PictureType::OtherIcon => ArtworkType::Icon,
        PictureType::CoverFront => ArtworkType::FrontCover,
        PictureType::CoverBack => ArtworkType::BackCover,
        PictureType::Leaflet => ArtworkType::Leaflet,
        PictureType::Media => ArtworkType::Media,
        PictureType::LeadArtist => ArtworkType::LeadArtist,
        PictureType::Artist => ArtworkType::Artist,
        PictureType::Conductor => ArtworkType::Conductor,
        PictureType::Band => ArtworkType::Band,
        PictureType::Composer => ArtworkType::Composer,
        PictureType::Lyricist => ArtworkType::Lyricist,
        PictureType::RecordingLocation => ArtworkType::RecordingLocation,
        PictureType::DuringRecording => ArtworkType::DuringRecording,
        PictureType::DuringPerformance => ArtworkType::DuringPerformance,
        PictureType::ScreenCapture => ArtworkType::MovieCapture,
        PictureType::BrightFish => ArtworkType::BrightColouredFish,
        PictureType::Illustration => ArtworkType::Illustration,
        PictureType::BandLogo => ArtworkType::BandLogo,
        PictureType::PublisherLogo => ArtworkType::PublisherLogo,
        PictureType::Undefined(value) => ArtworkType::Unknown(value),
    }
}

fn to_picture_type(value: &ArtworkType) -> PictureType {
    match value {
        ArtworkType::Other => PictureType::Other,
        ArtworkType::Icon => PictureType::OtherIcon,
        ArtworkType::FrontCover => PictureType::CoverFront,
        ArtworkType::BackCover => PictureType::CoverBack,
        ArtworkType::Leaflet => PictureType::Leaflet,
        ArtworkType::Media => PictureType::Media,
        ArtworkType::LeadArtist => PictureType::LeadArtist,
        ArtworkType::Artist => PictureType::Artist,
        ArtworkType::Conductor => PictureType::Conductor,
        ArtworkType::Band => PictureType::Band,
        ArtworkType::Composer => PictureType::Composer,
        ArtworkType::Lyricist => PictureType::Lyricist,
        ArtworkType::RecordingLocation => PictureType::RecordingLocation,
        ArtworkType::DuringRecording => PictureType::DuringRecording,
        ArtworkType::DuringPerformance => PictureType::DuringPerformance,
        ArtworkType::MovieCapture => PictureType::ScreenCapture,
        ArtworkType::BrightColouredFish => PictureType::BrightFish,
        ArtworkType::Illustration => PictureType::Illustration,
        ArtworkType::BandLogo => PictureType::BandLogo,
        ArtworkType::PublisherLogo => PictureType::PublisherLogo,
        ArtworkType::Unknown(value) => PictureType::Undefined(*value),
    }
}

fn text<'a>(tag: &'a Tag, id: &str) -> Option<&'a str> {
    tag.get(id).and_then(|frame| frame.content().text())
}
