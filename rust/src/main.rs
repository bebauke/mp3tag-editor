use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mp3tag_core::actions::ActionRegistry;
use mp3tag_core::library::{LibraryFile, LibraryState, MetadataField, SortColumn};
use mp3tag_core::lookup::{
    LookupCandidate, LookupProvider, LookupQuery, MatchConfidence, OfflineMockProvider,
    ProviderKind,
};
use mp3tag_core::model::NumberPair;
use mp3tag_core::model::{Artwork, ArtworkType};
use mp3tag_core::rename::{RenameInput, RenameSettings, plan_rename};
use mp3tag_core::settings::Settings;
use mp3tag_core::ui::{FileRow, MainWindow};
use slint::{ComponentHandle, ModelRc, VecModel};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ui = MainWindow::new()?;
    ActionRegistry::new()
        .validate()
        .expect("built-in action registry must be valid");
    let state = Rc::new(RefCell::new(LibraryState::default()));
    let settings = Rc::new(RefCell::new(
        settings_path()
            .and_then(|path| Settings::load_from_path(&path).ok())
            .unwrap_or_default(),
    ));
    set_rows(&ui, &state.borrow());
    clear_editor(&ui);

    {
        let state = Rc::clone(&state);
        let settings = Rc::clone(&settings);
        let weak_ui = ui.as_weak();
        ui.on_action_requested(move |action| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            match action.as_str() {
                "open-files" => ui.invoke_browse_requested(),
                "quit" => {
                    let _ = ui.window().hide();
                }
                "save" => ui.set_status_text(
                    "Speichern über die Toolbar oder nach einer Änderung verfügbar".into(),
                ),
                "save-all" => {
                    let mut session = state.borrow_mut();
                    if ui.get_dirty() {
                        sync_editor_to_active(&mut session, &ui, None);
                    }
                    let report = session.save_all();
                    set_rows(&ui, &session);
                    ui.set_status_text(
                        format!("{} Datei(en) gespeichert", report.succeeded.len()).into(),
                    );
                }
                "undo" => {
                    let mut session = state.borrow_mut();
                    let count = session.undo();
                    set_rows(&ui, &session);
                    ui.set_status_text(format!("{count} Datei(en) zurückgesetzt").into());
                }
                "redo" => {
                    let mut session = state.borrow_mut();
                    let count = session.redo();
                    set_rows(&ui, &session);
                    ui.set_status_text(format!("{count} Datei(en) wiederhergestellt").into());
                }
                "file-browser" | "filter" => {
                    ui.set_status_text(format!("Ansicht: {action}").into());
                }
                "lookup" | "lookup-sources" => {
                    let session = state.borrow();
                    let query = session
                        .active_file
                        .and_then(|id| session.files.get(&id))
                        .and_then(|file| file.metadata.title.clone())
                        .unwrap_or_default();
                    ui.set_lookup_query(query.into());
                    ui.set_lookup_result(
                        "Provider-Vorschau starten, um mögliche Änderungen zu sehen".into(),
                    );
                    ui.set_lookup_visible(true);
                }
                "rename-preview" => {
                    ui.set_rename_preview_text("Muster eingeben und Vorschau aktualisieren".into());
                    ui.set_rename_visible(true);
                }
                "cluster" | "refresh" | "tags-from-filename" | "info" | "tag-editor" => {
                    ui.set_status_text(format!("Aktion: {action}").into());
                }
                "settings" => {
                    let current = settings.borrow();
                    ui.set_settings_recursive(current.recursive_scan);
                    ui.set_settings_show_hidden(current.show_hidden_files);
                    ui.set_settings_visible(true);
                }
                "help" => {
                    ui.set_status_text("Mp3tag Rust/Slint".into());
                }
                other => {
                    ui.set_status_text(format!("Aktion: {other}").into());
                }
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_lookup_requested(move |query| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let active = state
                .borrow()
                .active_file
                .and_then(|id| state.borrow().files.get(&id).cloned());
            let Some(file) = active else {
                ui.set_lookup_result("Keine Datei ausgewählt".into());
                return;
            };
            let candidate = LookupCandidate {
                provider: ProviderKind::MusicBrainz,
                id: "offline-preview".into(),
                title: Some(query.to_string()),
                artist: file.metadata.artists.first().cloned(),
                album: file.metadata.album.clone(),
                track_number: file.metadata.track.as_ref().map(|track| track.number),
                year: file.metadata.year.clone(),
                confidence: MatchConfidence::Exact,
                score: 100,
            };
            let provider = OfflineMockProvider::new(ProviderKind::MusicBrainz, vec![candidate]);
            let result = provider.lookup(
                &LookupQuery::from_metadata(&file.metadata),
                &mp3tag_core::lookup::CancellationToken::new(),
            );
            if let Some(candidate) = result.candidates.first() {
                let diff = candidate.preview_diff(&file.metadata);
                let changes = diff
                    .changes
                    .iter()
                    .map(|change| {
                        format!("{}: {:?} → {:?}", change.field, change.before, change.after)
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.set_lookup_result(format!("MusicBrainz Offline Preview\n{changes}").into());
                ui.set_status_text("Lookup-Vorschau erstellt".into());
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_sort_requested(move |column| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let mut session = state.borrow_mut();
            let requested = match column.as_str() {
                "filename" => SortColumn::Filename,
                "path" => SortColumn::Path,
                "format" => SortColumn::Format,
                "title" => SortColumn::Title,
                "artist" => SortColumn::Artist,
                "album" => SortColumn::Album,
                "state" => SortColumn::State,
                _ => return,
            };
            if session.sort.column == requested {
                session.sort.descending = !session.sort.descending;
            } else {
                session.sort.column = requested;
                session.sort.descending = false;
            }
            set_rows(&ui, &session);
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_filter_changed(move |query| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let mut session = state.borrow_mut();
            session.query = query.to_string();
            set_rows(&ui, &session);
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_batch_title_requested(move |title| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let mut session = state.borrow_mut();
            match session.edit_selected(MetadataField::Title, title.as_str()) {
                Ok(count) => {
                    set_rows(&ui, &session);
                    ui.set_status_text(format!("Titel auf {count} Datei(en) angewendet").into());
                }
                Err(error) => ui.set_status_text(format!("Batch-Fehler: {error}").into()),
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_selection_changed(move |index, selected| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let mut session = state.borrow_mut();
            let ids = session.visible_ids();
            let Some(id) = ids.get(index as usize).copied() else {
                return;
            };
            let _ = session.select(id, selected);
            set_rows(&ui, &session);
            ui.set_status_text(format!("{} Datei(en) ausgewählt", session.selection.len()).into());
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_rename_plan_requested(move |pattern| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let session = state.borrow();
            let Some(active) = session.active_file.and_then(|id| session.files.get(&id)) else {
                ui.set_rename_preview_text("Keine Datei ausgewählt".into());
                return;
            };
            let input = RenameInput {
                path: active.path.clone(),
                title: active.metadata.title.clone(),
                artist: active.metadata.artists.first().cloned(),
                album: active.metadata.album.clone(),
                track: active.metadata.track.as_ref().map(|track| track.number),
            };
            let settings = RenameSettings {
                pattern: pattern.to_string(),
                dry_run: true,
                existing_paths: session
                    .files
                    .values()
                    .map(|file| file.path.clone())
                    .collect(),
            };
            match plan_rename(&[input], &settings) {
                Ok(plan) => {
                    let preview = plan
                        .operations
                        .first()
                        .map(|operation| {
                            format!(
                                "{} → {}",
                                operation.source.display(),
                                operation.destination.display()
                            )
                        })
                        .unwrap_or_else(|| "Keine Änderung geplant".to_owned());
                    ui.set_rename_preview_text(preview.into());
                    ui.set_status_text("Rename-Vorschau erstellt".into());
                }
                Err(error) => {
                    ui.set_rename_preview_text(format!("Fehler: {error}").into());
                    ui.set_status_text("Rename-Muster ungültig".into());
                }
            }
        });
    }

    {
        let settings = Rc::clone(&settings);
        let weak_ui = ui.as_weak();
        ui.on_settings_saved(move |recursive, show_hidden| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let mut current = settings.borrow_mut();
            current.recursive_scan = recursive;
            current.show_hidden_files = show_hidden;
            if let Some(path) = settings_path() {
                let _ = current.save_to_path(&path);
            }
            ui.set_status_text("Einstellungen gespeichert".into());
        });
    }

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
        let settings = Rc::clone(&settings);
        let weak_ui = ui.as_weak();
        ui.on_folder_requested(move || {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let Some(path) = rfd::FileDialog::new().pick_folder() else {
                return;
            };
            let recursive = settings.borrow().recursive_scan;
            let mut session = state.borrow_mut();
            let report = session.open_folder(path, recursive);
            if let Some(id) = report.added.last().copied() {
                session.active_file = Some(id);
                set_rows(&ui, &session);
                if let Some(file) = session.files.get(&id) {
                    populate_editor(&ui, file);
                }
                ui.set_status_text(format!("{} Dateien geladen", report.added.len()).into());
            } else {
                ui.set_status_text("Keine unterstützten MP3-Dateien gefunden".into());
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_cover_import_requested(move || {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Bilder", &["jpg", "jpeg", "png", "webp"])
                .pick_file()
            else {
                return;
            };
            let Ok(data) = fs::read(&path) else {
                ui.set_status_text("Cover konnte nicht gelesen werden".into());
                return;
            };
            let mime_type = match path.extension().and_then(|extension| extension.to_str()) {
                Some("png") => "image/png",
                Some("webp") => "image/webp",
                _ => "image/jpeg",
            };
            let artwork = Artwork {
                mime_type: mime_type.to_owned(),
                picture_type: ArtworkType::FrontCover,
                description: String::new(),
                data,
            };
            let mut session = state.borrow_mut();
            let Some(active) = session.active_file else {
                return;
            };
            if let Some(file) = session.files.get_mut(&active) {
                file.metadata.artwork = vec![artwork];
                file.state = mp3tag_core::library::FileState::Dirty;
                let file = file.clone();
                populate_editor(&ui, &file);
                ui.set_status_text("Cover geändert — bitte speichern".into());
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_cover_remove_requested(move || {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let mut session = state.borrow_mut();
            let Some(active) = session.active_file else {
                return;
            };
            if let Some(file) = session.files.get_mut(&active) {
                file.metadata.artwork.clear();
                file.state = mp3tag_core::library::FileState::Dirty;
                let file = file.clone();
                populate_editor(&ui, &file);
                ui.set_status_text("Cover entfernt — bitte speichern".into());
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

            let mut session = state.borrow_mut();
            let report = session.open_files([PathBuf::from(path.as_str())]);
            if let Some(id) = report.added.last().copied() {
                session.active_file = Some(id);
                set_rows(&ui, &session);
                if let Some(file) = session.files.get(&id) {
                    populate_editor(&ui, file);
                }
                ui.set_status_text("Datei geladen".into());
            } else {
                let message = report
                    .failed
                    .first()
                    .map(|failure| failure.message.clone())
                    .unwrap_or_else(|| "Datei wurde bereits geladen".to_owned());
                ui.set_status_text(format!("Laden fehlgeschlagen: {message}").into());
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_file_selected(move |index| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let mut session = state.borrow_mut();
            let ids = session.visible_ids();
            let Some(id) = ids.get(index as usize).copied() else {
                return;
            };
            session.clear_selection();
            let _ = session.select(id, true);
            set_rows(&ui, &session);
            if let Some(file) = session.files.get(&id) {
                populate_editor(&ui, file);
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
            let mut session = state.borrow_mut();
            let Some(active) = session.active_file else {
                ui.set_status_text("Keine Datei geladen".into());
                return;
            };
            if session.files.get(&active).map(|file| file.path.as_path())
                != Some(Path::new(path.as_str()))
            {
                ui.set_status_text("Der Dateipfad wurde geändert; bitte erneut laden".into());
                return;
            }

            sync_editor_to_active(
                &mut session,
                &ui,
                Some((title.as_str(), artist.as_str(), album.as_str())),
            );

            let report = session.save_selected();
            set_rows(&ui, &session);
            if let Some(file) = session.files.get(&active) {
                populate_editor(&ui, file);
            }
            if report.succeeded.contains(&active) {
                ui.set_status_text("Gespeichert".into());
            } else {
                ui.set_status_text("Speichern fehlgeschlagen".into());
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

fn sync_editor_to_active(
    session: &mut LibraryState,
    ui: &MainWindow,
    common: Option<(&str, &str, &str)>,
) -> bool {
    let Some(active) = session.active_file else {
        return false;
    };
    session.clear_selection();
    let _ = session.select(active, true);
    let (title, artist, album) = common
        .map(|(title, artist, album)| (title.to_owned(), artist.to_owned(), album.to_owned()))
        .unwrap_or_else(|| {
            (
                ui.get_title_value().to_string(),
                ui.get_artist_value().to_string(),
                ui.get_album_value().to_string(),
            )
        });
    let edits = [
        (MetadataField::Title, title),
        (MetadataField::Artist, artist),
        (MetadataField::Album, album),
        (
            MetadataField::AlbumArtist,
            ui.get_album_artist_value().to_string(),
        ),
        (MetadataField::Composer, ui.get_composer_value().to_string()),
        (MetadataField::Genre, ui.get_genre_value().to_string()),
        (MetadataField::Year, ui.get_year_value().to_string()),
        (MetadataField::Track, ui.get_track_value().to_string()),
        (MetadataField::Disc, ui.get_disc_value().to_string()),
        (MetadataField::Comment, ui.get_comment_value().to_string()),
    ];
    for (field, value) in edits {
        let _ = session.edit_selected(field, &value);
    }
    true
}

fn set_rows(ui: &MainWindow, session: &LibraryState) {
    let visible_ids = session.visible_ids();
    let rows = visible_ids
        .iter()
        .filter_map(|id| session.files.get(id))
        .map(|file| file_row(file, session.selection.contains(&file.id)))
        .collect::<Vec<_>>();
    ui.set_files(ModelRc::from(Rc::new(VecModel::from(rows))));
    ui.set_file_count_text(format!("{} Dateien", session.files.len()).into());
    ui.set_selection_count(session.selection.len() as i32);
    ui.set_selected_index(
        session
            .active_file
            .and_then(|id| visible_ids.iter().position(|visible_id| *visible_id == id))
            .map(|index| index as i32)
            .unwrap_or(-1),
    );
}

fn file_row(file: &LibraryFile, selected: bool) -> FileRow {
    FileRow {
        filename: file_name(&file.path).into(),
        path: file
            .path
            .parent()
            .map(|parent| parent.to_string_lossy().into_owned())
            .unwrap_or_default()
            .into(),
        format: file_extension(&file.path).to_uppercase().into(),
        title: file.metadata.title.clone().unwrap_or_default().into(),
        artist: file
            .metadata
            .artists
            .first()
            .cloned()
            .unwrap_or_default()
            .into(),
        album: file.metadata.album.clone().unwrap_or_default().into(),
        track: format_pair(file.metadata.track.as_ref()).into(),
        year: file.metadata.year.clone().unwrap_or_default().into(),
        genre: file
            .metadata
            .genre
            .first()
            .cloned()
            .unwrap_or_default()
            .into(),
        length: "".into(),
        bitrate: "".into(),
        selected,
        state: format!("{:?}", file.state).into(),
        error_text: file
            .error
            .as_ref()
            .map(|error| error.message.clone())
            .unwrap_or_default()
            .into(),
    }
}

fn populate_editor(ui: &MainWindow, file: &LibraryFile) {
    ui.set_file_path(file.path.to_string_lossy().into_owned().into());
    ui.set_current_file_name(file_name(&file.path).into());
    ui.set_format_label(file_extension(&file.path).to_uppercase().into());
    ui.set_title_value(file.metadata.title.clone().unwrap_or_default().into());
    ui.set_artist_value(
        file.metadata
            .artists
            .first()
            .cloned()
            .unwrap_or_default()
            .into(),
    );
    ui.set_album_value(file.metadata.album.clone().unwrap_or_default().into());
    ui.set_album_artist_value(
        file.metadata
            .album_artist
            .clone()
            .unwrap_or_default()
            .into(),
    );
    ui.set_composer_value(file.metadata.composer.clone().unwrap_or_default().into());
    ui.set_genre_value(file.metadata.genre.join("; ").into());
    ui.set_year_value(file.metadata.year.clone().unwrap_or_default().into());
    ui.set_track_value(format_pair(file.metadata.track.as_ref()).into());
    ui.set_disc_value(format_pair(file.metadata.disc.as_ref()).into());
    ui.set_comment_value(file.metadata.comment.clone().unwrap_or_default().into());
    if let Some(artwork) = file.metadata.artwork.first() {
        ui.set_cover_image(slint::Image::load_from_data(&artwork.data, None).unwrap_or_default());
    } else {
        ui.set_cover_image(slint::Image::default());
    }
    ui.set_has_file(true);
    ui.set_dirty(file.state == mp3tag_core::library::FileState::Dirty);
}

fn clear_editor(ui: &MainWindow) {
    ui.set_has_file(false);
    ui.set_dirty(false);
    ui.set_status_text("Dateipfad unten eingeben und „Laden“ drücken".into());
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Unbenannte Datei".to_owned())
}

fn file_extension(path: &Path) -> String {
    path.extension()
        .map(|extension| extension.to_string_lossy().into_owned())
        .unwrap_or_else(|| "UNBEKANNT".to_owned())
}

fn format_pair(pair: Option<&NumberPair>) -> String {
    pair.map(|pair| match pair.total {
        Some(total) => format!("{}/{}", pair.number, total),
        None => pair.number.to_string(),
    })
    .unwrap_or_default()
}

fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))?;
    Some(base.join("Mp3tag").join("settings.json"))
}
