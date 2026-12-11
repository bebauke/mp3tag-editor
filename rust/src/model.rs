use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A number with an optional total, such as track `3/12`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NumberPair {
    pub number: u32,
    pub total: Option<u32>,
}

impl NumberPair {
    pub const fn new(number: u32, total: Option<u32>) -> Self {
        Self { number, total }
    }
}

/// The semantic kind of an embedded picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArtworkType {
    Other,
    Icon,
    FrontCover,
    BackCover,
    Leaflet,
    Media,
    LeadArtist,
    Artist,
    Conductor,
    Band,
    Composer,
    Lyricist,
    RecordingLocation,
    DuringRecording,
    DuringPerformance,
    MovieCapture,
    BrightColouredFish,
    Illustration,
    BandLogo,
    PublisherLogo,
    Unknown(u8),
}

/// Embedded artwork kept opaque at the domain boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artwork {
    pub mime_type: String,
    pub picture_type: ArtworkType,
    pub description: String,
    #[serde(with = "serde_bytes")]
    pub data: Vec<u8>,
}

/// Format-independent metadata used by the application and future adapters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackMetadata {
    pub title: Option<String>,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub composer: Option<String>,
    pub genre: Vec<String>,
    pub year: Option<String>,
    pub track: Option<NumberPair>,
    pub disc: Option<NumberPair>,
    pub comment: Option<String>,
    pub copyright: Option<String>,
    pub encoder: Option<String>,
    /// Fields not yet normalized by an adapter are retained here.
    pub custom: BTreeMap<String, Vec<String>>,
    pub artwork: Vec<Artwork>,
}

/// Parse a value such as `3/12` or `3`.
pub fn parse_number_pair(value: &str) -> Option<NumberPair> {
    let mut parts = value.splitn(2, '/');
    let number = parts.next()?.trim().parse().ok()?;
    let total = parts.next().and_then(|part| {
        let part = part.trim();
        (!part.is_empty()).then(|| part.parse().ok()).flatten()
    });
    Some(NumberPair::new(number, total))
}

#[cfg(test)]
mod tests {
    use super::{NumberPair, parse_number_pair};

    #[test]
    fn parses_number_with_total() {
        assert_eq!(
            parse_number_pair(" 3 / 12 "),
            Some(NumberPair::new(3, Some(12)))
        );
    }

    #[test]
    fn parses_number_without_total() {
        assert_eq!(parse_number_pair("3"), Some(NumberPair::new(3, None)));
    }

    #[test]
    fn rejects_invalid_numbers() {
        assert_eq!(parse_number_pair("track"), None);
        assert_eq!(parse_number_pair(""), None);
    }
}
