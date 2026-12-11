# MP3Tag Editor — Rust/Slint

This directory contains the clean-room Rust rewrite. The Python tree at the
repository root is retained as historical reference material.

## Run

From this directory:

```powershell
cargo run -- path\to\file.mp3
```

The current UI supports loading an ID3-tagged file, editing title, artist and
album, and saving through the validated atomic-write path.

![Rust/Slint editor preview](../docs/rust-screenshots/editor.png)

## Checks

```powershell
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

## UI screenshot

The README screenshot is generated from the Rust/Slint UI with the headless
software renderer:

```powershell
cargo run --example capture_ui -- ..\docs\rust-screenshots\editor.png
```

UI tests use Slint's headless testing backend. They do not require a display
server and focus on property binding and callback contracts. Business logic
is tested separately in `app.rs` and the metadata roundtrip tests.
