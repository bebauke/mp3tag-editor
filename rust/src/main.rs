use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use mp3tag_core::app::{EditorState, ExtendedFields};
use mp3tag_core::model::NumberPair;
use mp3tag_core::ui::{FileRow, MainWindow};
use slint::{ComponentHandle, ModelRc, VecModel};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ui = MainWindow::new()?;
    ui.set_files(ModelRc::from(Rc::new(
        VecModel::from(Vec::<FileRow>::new()),
    )));
    let state: Rc<RefCell<Option<EditorState>>> = Rc::new(RefCell::new(None));

    {
        let weak_ui = ui.as_weak();
        ui.on_browse_requested(move || {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Audiodateien", &["mp3", "flac", "m4a", "ogg", "wav"])
                .pick_file()
            {
                let path = path.to_string_lossy().into_owned();
                ui.set_file_path(path.clone().into());
                ui.invoke_load_requested(path.into());
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_load_requested(move |path| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            if path.trim().is_empty() {
                ui.set_status_text("Bitte zuerst einen Dateipfad eingeben".into());
                return;
            }
            match EditorState::load(Path::new(path.as_str())) {
                Ok(loaded) => {
                    ui.set_file_path(path);
                    ui.set_current_file_name(
                        loaded
                            .path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "Unbenannte Datei".to_owned())
                            .into(),
                    );
                    ui.set_format_label(
                        loaded
                            .path
                            .extension()
                            .map(|extension| extension.to_string_lossy().to_uppercase())
                            .unwrap_or_else(|| "UNBEKANNT".to_owned())
                            .into(),
                    );
                    ui.set_files(ModelRc::from(Rc::new(VecModel::from(vec![FileRow {
                        filename: loaded
                            .path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_default()
                            .into(),
                        path: loaded
                            .path
                            .parent()
                            .map(|parent| parent.to_string_lossy().into_owned())
                            .unwrap_or_default()
                            .into(),
                        format: loaded
                            .path
                            .extension()
                            .map(|extension| extension.to_string_lossy().to_uppercase())
                            .unwrap_or_default()
                            .into(),
                        title: loaded.metadata.title.clone().unwrap_or_default().into(),
                        artist: loaded
                            .metadata
                            .artists
                            .first()
                            .cloned()
                            .unwrap_or_default()
                            .into(),
                        album: loaded.metadata.album.clone().unwrap_or_default().into(),
                        track: loaded
                            .metadata
                            .track
                            .as_ref()
                            .map(|track| track.number.to_string())
                            .unwrap_or_default()
                            .into(),
                        year: loaded.metadata.year.clone().unwrap_or_default().into(),
                        genre: loaded
                            .metadata
                            .genre
                            .first()
                            .cloned()
                            .unwrap_or_default()
                            .into(),
                        length: "".into(),
                        bitrate: "".into(),
                    }]))));
                    ui.set_selected_index(0);
                    ui.set_file_count_text("1 Datei".into());
                    ui.set_title_value(loaded.metadata.title.clone().unwrap_or_default().into());
                    ui.set_artist_value(
                        loaded
                            .metadata
                            .artists
                            .first()
                            .cloned()
                            .unwrap_or_default()
                            .into(),
                    );
                    ui.set_album_value(loaded.metadata.album.clone().unwrap_or_default().into());
                    ui.set_album_artist_value(
                        loaded
                            .metadata
                            .album_artist
                            .clone()
                            .unwrap_or_default()
                            .into(),
                    );
                    ui.set_composer_value(
                        loaded.metadata.composer.clone().unwrap_or_default().into(),
                    );
                    ui.set_genre_value(loaded.metadata.genre.join("; ").into());
                    ui.set_year_value(loaded.metadata.year.clone().unwrap_or_default().into());
                    ui.set_track_value(format_pair(loaded.metadata.track.as_ref()).into());
                    ui.set_disc_value(format_pair(loaded.metadata.disc.as_ref()).into());
                    ui.set_comment_value(
                        loaded.metadata.comment.clone().unwrap_or_default().into(),
                    );
                    ui.set_has_file(true);
                    ui.set_dirty(false);
                    ui.set_status_text("Datei geladen".into());
                    *state.borrow_mut() = Some(loaded);
                }
                Err(error) => {
                    *state.borrow_mut() = None;
                    ui.set_files(ModelRc::from(Rc::new(
                        VecModel::from(Vec::<FileRow>::new()),
                    )));
                    ui.set_selected_index(-1);
                    ui.set_file_count_text("0 Dateien".into());
                    ui.set_has_file(false);
                    ui.set_dirty(false);
                    ui.set_current_file_name("Keine Datei ausgewählt".into());
                    ui.set_format_label("—".into());
                    ui.set_title_value("".into());
                    ui.set_artist_value("".into());
                    ui.set_album_value("".into());
                    ui.set_album_artist_value("".into());
                    ui.set_composer_value("".into());
                    ui.set_genre_value("".into());
                    ui.set_year_value("".into());
                    ui.set_track_value("".into());
                    ui.set_disc_value("".into());
                    ui.set_comment_value("".into());
                    ui.set_status_text(format!("Laden fehlgeschlagen: {error}").into());
                }
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_save_requested(move |path, title, artist, album| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let mut state_ref = state.borrow_mut();
            let Some(current) = state_ref.as_mut() else {
                ui.set_status_text("Keine Datei geladen".into());
                return;
            };
            if current.path != Path::new(path.as_str()) {
                ui.set_status_text("Der Dateipfad wurde geändert; bitte erneut laden".into());
                return;
            }
            current.set_common_fields(title.to_string(), artist.to_string(), album.to_string());
            current.set_extended_fields(ExtendedFields {
                album_artist: ui.get_album_artist_value().to_string(),
                composer: ui.get_composer_value().to_string(),
                genre: ui.get_genre_value().to_string(),
                year: ui.get_year_value().to_string(),
                track: ui.get_track_value().to_string(),
                disc: ui.get_disc_value().to_string(),
                comment: ui.get_comment_value().to_string(),
            });
            match current.save() {
                Ok(_) => {
                    ui.set_dirty(false);
                    ui.set_status_text("Gespeichert".into());
                }
                Err(error) => {
                    ui.set_status_text(format!("Speichern fehlgeschlagen: {error}").into());
                }
            }
        });
    }

    if let Some(path) = std::env::args().nth(1) {
        ui.set_file_path(path.into());
        ui.invoke_load_requested(ui.get_file_path());
    }
    ui.run()?;
    Ok(())
}

fn format_pair(pair: Option<&NumberPair>) -> String {
    pair.map(|pair| match pair.total {
        Some(total) => format!("{}/{}", pair.number, total),
        None => pair.number.to_string(),
    })
    .unwrap_or_default()
}
