use std::error::Error;
use std::fs::File;
use std::path::{Path, PathBuf};

use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
use mp3tag_core::ui::{Appearance, FileRow, MainWindow};
use slint::{ComponentHandle, ModelRc, PhysicalSize, VecModel};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let output = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../docs/rust-screenshots/editor.png"));
    let appearance = match args.next().as_deref() {
        None | Some("light") => Appearance::Light,
        Some("dark") => Appearance::Dark,
        Some("system") => Appearance::System,
        Some(value) => return Err(format!("Unbekanntes Theme: {value}").into()),
    };

    let backend = TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        threading: false,
        renderer_name: Some("software".into()),
    });
    slint::platform::set_platform(Box::new(backend))?;

    let ui = MainWindow::new()?;
    ui.set_appearance(appearance);
    let rows = [
        "Morning Tide",
        "Glass Horizon",
        "Into the Blue",
        "Northern Lights",
        "Quiet Streets",
        "Homeward",
    ]
    .into_iter()
    .enumerate()
    .map(|(index, title)| FileRow {
        filename: format!("{:02} {title}.mp3", index + 1).into(),
        path: "C:\\Music\\Northern Lights".into(),
        format: "MP3".into(),
        title: title.into(),
        artist: "Harbor Echo".into(),
        album: "Northern Lights".into(),
        track: (index + 1).to_string().into(),
        year: "2026".into(),
        genre: "Indie Rock".into(),
        length: "04:32".into(),
        bitrate: "977 kbps".into(),
        selected: index == 0,
        state: "Bereit".into(),
        error_text: "".into(),
    })
    .collect::<Vec<_>>();
    ui.set_files(ModelRc::from(std::rc::Rc::new(VecModel::from(rows))));
    ui.set_selected_index(0);
    ui.set_file_count_text("6 Dateien".into());
    ui.set_selection_count(1);
    ui.set_active_selected(true);
    ui.set_file_path("C:\\Music\\Northern Lights\\01 Morning Tide.mp3".into());
    ui.set_current_file_name("01 Morning Tide.mp3".into());
    ui.set_format_label("MP3 · ID3v2.4".into());
    ui.set_title_value("Morning Tide".into());
    ui.set_artist_value("Harbor Echo".into());
    ui.set_album_value("Northern Lights".into());
    ui.set_album_artist_value("Harbor Echo".into());
    ui.set_composer_value("".into());
    ui.set_year_value("2026".into());
    ui.set_track_value("1/6".into());
    ui.set_genre_value("Indie Rock".into());
    ui.set_comment_value("".into());
    ui.set_disc_value("1/1".into());
    ui.set_cover_image(slint::Image::load_from_path(Path::new("ui/cover.svg"))?);
    ui.set_has_cover(true);
    ui.set_has_file(true);
    ui.set_dirty(true);
    ui.set_status_text("Vorschau der Rust/Slint-Version".into());
    ui.window().set_size(PhysicalSize::new(1536, 940));
    ui.show()?;
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(250));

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
