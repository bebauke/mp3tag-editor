use std::error::Error;
use std::fs::File;
use std::path::{Path, PathBuf};

use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
use mp3tag_core::ui::{FileRow, MainWindow};
use slint::{ComponentHandle, ModelRc, VecModel};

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
    let rows = (1..=12)
        .map(|number| FileRow {
            filename: format!(
                "{number:02} {}.flac",
                if number == 1 {
                    "Morning Tide"
                } else {
                    "Northern Lights"
                }
            )
            .into(),
            path: "C:\\Music\\Northern Lights".into(),
            format: "FLAC".into(),
            title: if number == 1 {
                "Morning Tide"
            } else {
                "Northern Lights"
            }
            .into(),
            artist: "Harbor Echo".into(),
            album: "Northern Lights".into(),
            track: number.to_string().into(),
            year: "2026".into(),
            genre: "Indie Rock".into(),
            length: "04:32".into(),
            bitrate: "977 kbps".into(),
            selected: number == 1,
            state: "Ready".into(),
            error_text: "".into(),
        })
        .collect::<Vec<_>>();
    ui.set_files(ModelRc::from(std::rc::Rc::new(VecModel::from(rows))));
    ui.set_selected_index(0);
    ui.set_file_count_text("12 (1 ausgewählt)".into());
    ui.set_file_path("C:\\Music\\Beispiel\\track.mp3".into());
    ui.set_current_file_name("track.mp3".into());
    ui.set_format_label("MP3 · ID3v2.4".into());
    ui.set_title_value("Über den Wolken".into());
    ui.set_artist_value("Die Gruppe".into());
    ui.set_album_value("Beispielalbum".into());
    ui.set_album_artist_value("Harbor Echo".into());
    ui.set_composer_value("".into());
    ui.set_year_value("2026".into());
    ui.set_track_value("1/12".into());
    ui.set_genre_value("Indie Rock".into());
    ui.set_comment_value("".into());
    ui.set_disc_value("1/1".into());
    ui.set_cover_image(slint::Image::load_from_path(Path::new("ui/cover.svg"))?);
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
