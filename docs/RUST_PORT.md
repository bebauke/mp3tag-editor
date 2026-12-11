# Rust/Slint rewrite

The rewrite starts in `rust/` and is intentionally independent from the
inconsistent Python snapshot in `src/`.

## Current milestone: M1 core

- `model.rs` defines the format-independent metadata model.
- `metadata/id3.rs` provides the first adapter for ID3 tags.
- The adapter preserves existing frames when updating an existing file.
- Malformed existing ID3 data is rejected instead of being silently
  overwritten as a new tag.
- Artwork replacement is explicit and deterministic.
- `write_atomic` writes to a same-directory temporary copy, validates by
  reading it back, and only then replaces the original.
- No UI or network code is part of the core.

## Planned boundaries

```text
Slint UI -> application services -> metadata adapters -> filesystem
```

The Slint layer must never parse tags or write files directly. Each later
format adapter (FLAC, Ogg/Opus, MP4/M4A, WAV) will map to the same domain
model and document fields that cannot be represented without loss.

## Verification

Run from `rust/`:

```powershell
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

## UI test strategy

The UI uses three complementary test levels:

1. **State/service tests** (`src/app.rs`) verify dirty-state transitions and
   business rules without a UI backend.
2. **Headless Slint contract tests** (`tests/ui.rs`) use
   `i-slint-backend-testing` to instantiate the component, set properties and
   assert callback payloads. These are fast and stable on CI.
3. **Visual tests** should be added only for intentional layout changes using
   Slint's testing renderer and approved image snapshots. They are useful for
   spacing, clipping, focus and high-DPI regressions, but should not replace
   semantic callback tests.

The metadata roundtrip tests remain separate because a passing UI test must
not be mistaken for proof that a media file was written correctly.

The Python files are reference material only. Their provenance and licensing
are inconsistent, so the Rust implementation is a clean-room rewrite and
must not copy code or assume that the repository-level `LICENSE` covers every
file under `src/`.
