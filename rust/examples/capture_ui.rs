use std::error::Error;
use std::fs::File;
use std::path::PathBuf;

use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
use mp3tag_core::ui::MainWindow;
use slint::ComponentHandle;

fn main() -> Result<(), Box<dyn Error>> {
    let output = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../docs/rust-screenshots/editor.png"));

    let backend = TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        threading: false,
        renderer_name: Some("software".into()),
    });
    slint::platform::set_platform(Box::new(backend))?;

    let ui = MainWindow::new()?;
    ui.set_file_path("C:\\Music\\Beispiel\\track.mp3".into());
    ui.set_current_file_name("track.mp3".into());
    ui.set_format_label("MP3 · ID3v2.4".into());
    ui.set_title_value("Über den Wolken".into());
    ui.set_artist_value("Die Gruppe".into());
    ui.set_album_value("Beispielalbum".into());
    ui.set_has_file(true);
    ui.set_dirty(true);
    ui.set_status_text("Vorschau der Rust/Slint-Version".into());
    ui.show()?;

    let snapshot = ui.window().take_snapshot()?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let file = File::create(&output)?;
    let mut encoder = png::Encoder::new(file, snapshot.width(), snapshot.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(snapshot.as_bytes())?;
    writer.finish()?;

    println!("Wrote {}", output.display());
    Ok(())
}
