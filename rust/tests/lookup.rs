#[path = "../src/lookup.rs"]
mod lookup;
#[path = "../src/model.rs"]
mod model;

use lookup::{
    CancellationToken, LookupCandidate, LookupError, LookupProvider, LookupQuery, LookupStatus,
    MatchConfidence, OfflineMockProvider, PreviewDiff, ProviderKind,
};
use model::{NumberPair, TrackMetadata};

fn candidate(id: &str, confidence: MatchConfidence, score: u8) -> LookupCandidate {
    LookupCandidate {
        provider: ProviderKind::MusicBrainz,
        id: id.into(),
        title: Some("Song".into()),
        artist: Some("Artist".into()),
        album: Some("Album".into()),
        track_number: Some(2),
        year: Some("2026".into()),
        confidence,
        score,
    }
}

#[test]
fn maps_query_and_candidate_to_metadata() {
    let metadata = TrackMetadata {
        title: Some("Song".into()),
        artists: vec!["Artist".into()],
        album: Some("Album".into()),
        track: Some(NumberPair::new(2, Some(10))),
        ..TrackMetadata::default()
    };
    let query = LookupQuery::from_metadata(&metadata);
    assert_eq!(query.title.as_deref(), Some("Song"));
    assert_eq!(query.track_number, Some(2));
    assert_eq!(
        candidate("mbid", MatchConfidence::Exact, 100).to_metadata(),
        TrackMetadata {
            title: Some("Song".into()),
            artists: vec!["Artist".into()],
            album: Some("Album".into()),
            year: Some("2026".into()),
            track: Some(NumberPair::new(2, None)),
            ..TrackMetadata::default()
        }
    );
}

#[test]
fn ranks_by_confidence_then_score() {
    let provider = OfflineMockProvider::new(
        ProviderKind::Discogs,
        vec![
            candidate("low", MatchConfidence::Low, 100),
            candidate("high", MatchConfidence::High, 60),
            candidate("exact", MatchConfidence::Exact, 1),
            candidate("high-best", MatchConfidence::High, 90),
        ],
    );
    let result = provider.lookup(
        &LookupQuery {
            title: Some("Song".into()),
            ..LookupQuery::default()
        },
        &CancellationToken::new(),
    );
    let ids: Vec<_> = result
        .candidates
        .iter()
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(ids, ["exact", "high-best", "high", "low"]);
}

#[test]
fn cancellation_is_reported_without_candidates() {
    let provider = OfflineMockProvider::new(
        ProviderKind::AcoustID,
        vec![candidate("id", MatchConfidence::Exact, 100)],
    );
    let token = CancellationToken::new();
    token.cancel();
    let result = provider.lookup(
        &LookupQuery {
            fingerprint: Some("fp".into()),
            ..LookupQuery::default()
        },
        &token,
    );
    assert_eq!(result.status, LookupStatus::Cancelled);
    assert!(result.candidates.is_empty());
}

#[test]
fn provider_error_and_invalid_query_are_distinct() {
    let failing = OfflineMockProvider::failing(
        ProviderKind::MusicBrainz,
        LookupError::Provider("offline fixture failed".into()),
    );
    let result = failing.lookup(
        &LookupQuery {
            title: Some("Song".into()),
            ..LookupQuery::default()
        },
        &CancellationToken::new(),
    );
    assert_eq!(
        result.status,
        LookupStatus::Failed(LookupError::Provider("offline fixture failed".into()))
    );
    let invalid = OfflineMockProvider::new(ProviderKind::Discogs, Vec::new())
        .lookup(&LookupQuery::default(), &CancellationToken::new());
    assert_eq!(
        invalid.status,
        LookupStatus::Failed(LookupError::InvalidQuery)
    );
}

#[test]
fn preview_diff_contains_only_changed_fields() {
    let current = TrackMetadata {
        title: Some("Old".into()),
        artists: vec!["Artist".into()],
        album: Some("Album".into()),
        track: Some(NumberPair::new(1, None)),
        ..TrackMetadata::default()
    };
    let diff = candidate("id", MatchConfidence::High, 80).preview_diff(&current);
    assert_eq!(
        diff,
        PreviewDiff {
            changes: vec![
                lookup::FieldChange {
                    field: "title".into(),
                    before: Some("Old".into()),
                    after: Some("Song".into()),
                },
                lookup::FieldChange {
                    field: "year".into(),
                    before: None,
                    after: Some("2026".into()),
                },
                lookup::FieldChange {
                    field: "track_number".into(),
                    before: Some("1".into()),
                    after: Some("2".into()),
                },
            ],
        }
    );
    assert!(!diff.is_empty());
}
