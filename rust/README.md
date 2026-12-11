# MP3Tag Editor — Rust/Slint

This directory contains the clean-room Rust rewrite. The Python tree at the
repository root is retained as historical reference material.

## Run

From this directory:

```powershell
cargo run -- path\to\file.mp3
```

Open MP3 files or a folder from the right-hand action sidebar. Edit tags in the
left pane and use the sidebar to save the selection, edit a batch title, manage
the current cover, or open the rename and offline lookup previews.

**Settings → Appearance** offers System, Light, and Dark. The application and
standard Slint Fluent widgets use the same palette. System follows the desktop,
and an explicit choice is saved for the next launch.

![Rust/Slint editor, light theme](../docs/rust-screenshots/editor.png)

[Dark theme screenshot](../docs/rust-screenshots/editor-dark.png)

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
cargo run --example capture_ui -- ..\docs\rust-screenshots\editor.png light
cargo run --example capture_ui -- ..\docs\rust-screenshots\editor-dark.png dark
```

UI tests use Slint's headless testing backend. They do not require a display
server and focus on property binding and callback contracts. Business logic
is tested separately in `app.rs` and the metadata roundtrip tests.
