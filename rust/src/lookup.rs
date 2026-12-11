//! Provider-independent metadata lookup primitives.
//!
//! This module intentionally contains no HTTP or provider SDK code. Concrete
//! providers can implement [`LookupProvider`] and translate their response
//! into the common candidate model.

use std::cmp::Ordering;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering as AtomicOrdering},
};

use crate::model::TrackMetadata;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProviderKind {
    MusicBrainz,
    Discogs,
    AcoustID,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LookupQuery {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track_number: Option<u32>,
    pub duration_seconds: Option<u32>,
    pub fingerprint: Option<String>,
}

impl LookupQuery {
    pub fn from_metadata(metadata: &TrackMetadata) -> Self {
        Self {
            title: metadata.title.clone(),
            artist: metadata.artists.first().cloned(),
            album: metadata.album.clone(),
            track_number: metadata.track.as_ref().map(|number| number.number),
            duration_seconds: None,
            fingerprint: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.artist.is_none()
            && self.album.is_none()
            && self.track_number.is_none()
            && self.duration_seconds.is_none()
            && self.fingerprint.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[allow(dead_code)]
pub enum MatchConfidence {
    Low,
    Medium,
    High,
    Exact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupCandidate {
    pub provider: ProviderKind,
    pub id: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track_number: Option<u32>,
    pub year: Option<String>,
    pub confidence: MatchConfidence,
    /// A provider-independent tie breaker in the range 0..=100.
    pub score: u8,
}

impl LookupCandidate {
    pub fn to_metadata(&self) -> TrackMetadata {
        TrackMetadata {
            title: self.title.clone(),
            artists: self.artist.iter().cloned().collect(),
            album: self.album.clone(),
            year: self.year.clone(),
            track: self.track_number.map(|number| crate::model::NumberPair {
                number,
                total: None,
            }),
            ..TrackMetadata::default()
        }
    }

    pub fn preview_diff(&self, current: &TrackMetadata) -> PreviewDiff {
        let proposed = self.to_metadata();
        let mut changes = Vec::new();
        add_change(&mut changes, "title", &current.title, &proposed.title);
        add_change(
            &mut changes,
            "artist",
            &current.artists.first().cloned(),
            &proposed.artists.first().cloned(),
        );
        add_change(&mut changes, "album", &current.album, &proposed.album);
        add_change(&mut changes, "year", &current.year, &proposed.year);
        add_change(
            &mut changes,
            "track_number",
            &current.track.as_ref().map(|n| n.number),
            &self.track_number,
        );
        PreviewDiff { changes }
    }
}

fn add_change<T: PartialEq + ToString>(
    changes: &mut Vec<FieldChange>,
    field: &str,
    before: &Option<T>,
    after: &Option<T>,
) {
    if before != after {
        changes.push(FieldChange {
            field: field.to_owned(),
            before: before.as_ref().map(ToString::to_string),
            after: after.as_ref().map(ToString::to_string),
        });
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldChange {
    pub field: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PreviewDiff {
    pub changes: Vec<FieldChange>,
}

impl PreviewDiff {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum LookupError {
    Cancelled,
    InvalidQuery,
    Provider(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupStatus {
    Complete,
    Cancelled,
    Failed(LookupError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupResult {
    pub provider: ProviderKind,
    pub candidates: Vec<LookupCandidate>,
    pub status: LookupStatus,
}

impl LookupResult {
    pub fn complete(provider: ProviderKind, candidates: Vec<LookupCandidate>) -> Self {
        Self {
            provider,
            candidates: rank_candidates(candidates),
            status: LookupStatus::Complete,
        }
    }

    pub fn cancelled(provider: ProviderKind) -> Self {
        Self {
            provider,
            candidates: Vec::new(),
            status: LookupStatus::Cancelled,
        }
    }

    pub fn failed(provider: ProviderKind, error: LookupError) -> Self {
        Self {
            provider,
            candidates: Vec::new(),
            status: LookupStatus::Failed(error),
        }
    }

    #[allow(dead_code)]
    pub fn is_success(&self) -> bool {
        self.status == LookupStatus::Complete
    }
}

pub fn rank_candidates(mut candidates: Vec<LookupCandidate>) -> Vec<LookupCandidate> {
    candidates.sort_by(|left, right| {
        right
            .confidence
            .cmp(&left.confidence)
            .then_with(|| right.score.cmp(&left.score))
            .then_with(|| left.provider.cmp(&right.provider))
            .then_with(|| left.id.cmp(&right.id))
    });
    candidates
}

pub trait LookupProvider: Send + Sync {
    #[allow(dead_code)]
    fn kind(&self) -> ProviderKind;
    fn lookup(&self, query: &LookupQuery, cancellation: &CancellationToken) -> LookupResult;
}

#[derive(Debug, Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, AtomicOrdering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(AtomicOrdering::Acquire)
    }
}

#[derive(Debug, Clone)]
pub struct OfflineMockProvider {
    kind: ProviderKind,
    candidates: Vec<LookupCandidate>,
    error: Option<LookupError>,
}

impl OfflineMockProvider {
    pub fn new(kind: ProviderKind, candidates: Vec<LookupCandidate>) -> Self {
        Self {
            kind,
            candidates,
            error: None,
        }
    }

    pub fn failing(kind: ProviderKind, error: LookupError) -> Self {
        Self {
            kind,
            candidates: Vec::new(),
            error: Some(error),
        }
    }
}

impl LookupProvider for OfflineMockProvider {
    fn kind(&self) -> ProviderKind {
        self.kind
    }

    fn lookup(&self, query: &LookupQuery, cancellation: &CancellationToken) -> LookupResult {
        if cancellation.is_cancelled() {
            return LookupResult::cancelled(self.kind);
        }
        if query.is_empty() {
            return LookupResult::failed(self.kind, LookupError::InvalidQuery);
        }
        if let Some(error) = &self.error {
            return LookupResult::failed(self.kind, error.clone());
        }
        LookupResult::complete(self.kind, self.candidates.clone())
    }
}

impl Ord for ProviderKind {
    fn cmp(&self, other: &Self) -> Ordering {
        (*self as u8).cmp(&(*other as u8))
    }
}

impl PartialOrd for ProviderKind {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
