use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mp3tag_core::actions::ActionRegistry;
use mp3tag_core::artwork::{CoverSettings, plan_artwork_save};
use mp3tag_core::library::{
    LibraryFile, LibraryState, MetadataField, OpenReport, SaveReport, SortColumn,
};
use mp3tag_core::lookup::{
    LookupCandidate, LookupProvider, LookupQuery, MatchConfidence, OfflineMockProvider,
    ProviderKind,
};
use mp3tag_core::model::NumberPair;
use mp3tag_core::model::{Artwork, ArtworkType};
use mp3tag_core::rename::{RenameInput, RenameSettings, plan_rename};
use mp3tag_core::settings::{Settings, Theme};
use mp3tag_core::ui::{Appearance, FileRow, MainWindow};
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
    {
        let current = settings.borrow();
        apply_theme(&ui, current.theme);
        ui.set_show_filter(current.filter_bar);
        ui.set_show_files(current.view.show_file_list);
        ui.set_show_editor(current.view.show_tag_editor);
        ui.set_show_cover(current.view.show_cover_art);
    }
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
                "save-all" => {
                    let mut session = state.borrow_mut();
                    if !keep_editor(&mut session, &ui) {
                        return;
                    }
                    let report = session.save_all();
                    set_rows(&ui, &session);
                    show_save_report(&ui, &report);
                }
                "undo" => {
                    let mut session = state.borrow_mut();
                    if !keep_editor(&mut session, &ui) {
                        return;
                    }
                    let count = session.undo();
                    show_active(&ui, &session);
                    set_rows(&ui, &session);
                    ui.set_status_text(format!("{count} Datei(en) zurückgesetzt").into());
                }
                "redo" => {
                    let mut session = state.borrow_mut();
                    if ui.get_dirty() {
                        return;
                    }
                    let count = session.redo();
                    show_active(&ui, &session);
                    set_rows(&ui, &session);
                    ui.set_status_text(format!("{count} Datei(en) wiederhergestellt").into());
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
                "tag-editor" => ui.set_show_editor(true),
                "info" => {
                    let session = state.borrow();
                    if let Some(file) = session.active_file.and_then(|id| session.files.get(&id)) {
                        let size = fs::metadata(&file.path)
                            .map(|metadata| format!("{} Bytes", metadata.len()))
                            .unwrap_or_else(|error| error.to_string());
                        rfd::MessageDialog::new()
                            .set_title("Dateiinformationen")
                            .set_description(format!(
                                "{}\n{size}\n{} eingebettete Cover",
                                file.path.display(),
                                file.metadata.artwork.len()
                            ))
                            .show();
                    }
                }
                "settings" => {
                    let current = settings.borrow();
                    ui.set_settings_recursive(current.recursive_scan);
                    ui.set_settings_show_hidden(current.show_hidden_files);
                    ui.set_settings_theme_index(match current.theme {
                        Theme::System => 0,
                        Theme::Light => 1,
                        Theme::Dark => 2,
                    });
                    ui.set_settings_visible(true);
                }
                "help" => {
                    rfd::MessageDialog::new()
                        .set_title("Über Mp3tag")
                        .set_description(concat!(
                            "Rust/Slint-Editor · ",
                            env!("CARGO_PKG_VERSION"),
                            "\nUnterstütztes Format: MP3 / ID3"
                        ))
                        .show();
                }
                _ => {}
            }
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.window().on_close_requested(move || {
            let Some(ui) = weak_ui.upgrade() else {
                return slint::CloseRequestResponse::HideWindow;
            };
            if (ui.get_dirty() || state.borrow().files.values().any(LibraryFile::has_changes))
                && rfd::MessageDialog::new()
                    .set_title("Ungespeicherte Änderungen")
                    .set_description("Anwendung beenden und ungespeicherte Änderungen verwerfen?")
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show()
                    != rfd::MessageDialogResult::Yes
            {
                return slint::CloseRequestResponse::KeepWindowShown;
            }
            slint::CloseRequestResponse::HideWindow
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
            if !keep_editor(&mut session, &ui) {
                return;
            }
            match session.edit_selected(MetadataField::Title, title.as_str()) {
                Ok(count) => {
                    show_active(&ui, &session);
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
            let active = session.active_file;
            let _ = session.select(id, selected);
            session.active_file = active;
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
        ui.on_settings_saved(move |recursive, show_hidden, theme_index| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let mut current = settings.borrow_mut();
            let mut updated = current.clone();
            updated.theme = match theme_index {
                1 => Theme::Light,
                2 => Theme::Dark,
                _ => Theme::System,
            };
            updated.recursive_scan = recursive;
            updated.show_hidden_files = show_hidden;
            updated.filter_bar = ui.get_show_filter();
            updated.view.show_file_list = ui.get_show_files();
            updated.view.show_tag_editor = ui.get_show_editor();
            updated.view.show_cover_art = ui.get_show_cover();
            match settings_path() {
                Some(path) => {
                    if let Err(error) = updated.save_to_path(&path) {
                        ui.set_status_text(
                            format!("Einstellungen nicht gespeichert: {error}").into(),
                        );
                        return;
                    }
                    ui.set_status_text("Einstellungen gespeichert".into());
                }
                None => ui.set_status_text("Kein Konfigurationsverzeichnis verfügbar".into()),
            }
            apply_theme(&ui, updated.theme);
            *current = updated;
        });
    }

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_browse_requested(move || {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            if let Some(paths) = rfd::FileDialog::new()
                .add_filter("MP3-Dateien", &["mp3"])
                .pick_files()
            {
                open_in_editor(&ui, &mut state.borrow_mut(), |session| {
                    session.open_files(paths)
                });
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
            let settings = settings.borrow();
            open_in_editor(&ui, &mut state.borrow_mut(), |session| {
                session.scan_folder(path, settings.recursive_scan, settings.show_hidden_files)
            });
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
            let mime_type = match data.as_slice() {
                [0xff, 0xd8, 0xff, ..] => "image/jpeg",
                [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => "image/png",
                [
                    b'R',
                    b'I',
                    b'F',
                    b'F',
                    _,
                    _,
                    _,
                    _,
                    b'W',
                    b'E',
                    b'B',
                    b'P',
                    ..,
                ] => "image/webp",
                _ => {
                    ui.set_status_text("Nur JPEG-, PNG- und WebP-Cover werden unterstützt".into());
                    return;
                }
            };
            if slint::Image::load_from_data(&data, None).is_err() {
                ui.set_status_text("Cover konnte nicht dekodiert werden".into());
                return;
            }
            let artwork = Artwork {
                mime_type: mime_type.to_owned(),
                picture_type: ArtworkType::FrontCover,
                description: String::new(),
                data,
            };
            let mut session = state.borrow_mut();
            if !keep_editor(&mut session, &ui) {
                return;
            }
            let Some(file) = session.active_file.and_then(|id| session.files.get(&id)) else {
                return;
            };
            let active = file.id;
            let plan = plan_artwork_save(
                &file.metadata.artwork,
                &[artwork],
                &CoverSettings::default(),
            );
            update_cover(
                &ui,
                &mut session,
                active,
                plan.embed,
                "Cover geändert — bitte speichern",
            );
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
            if !keep_editor(&mut session, &ui) {
                return;
            }
            let Some(file) = session.active_file.and_then(|id| session.files.get(&id)) else {
                return;
            };
            let Some(index) = preferred_cover(&file.metadata.artwork) else {
                return;
            };
            let mut remaining = file.metadata.artwork.clone();
            remaining.remove(index);
            let active = file.id;
            update_cover(
                &ui,
                &mut session,
                active,
                remaining,
                "Cover entfernt — bitte speichern",
            );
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

            open_in_editor(&ui, &mut state.borrow_mut(), |session| {
                session.open_files([PathBuf::from(path.as_str())])
            });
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
            if !keep_editor(&mut session, &ui) {
                return;
            }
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
        ui.on_save_requested(move |_, _, _, _| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
            let mut session = state.borrow_mut();
            if !keep_editor(&mut session, &ui) {
                return;
            }
            let report = session.save_selected();
            set_rows(&ui, &session);
            show_save_report(&ui, &report);
        });
    }

    if let Some(path) = std::env::args().nth(1) {
        ui.set_file_path(path.into());
        ui.invoke_load_requested(ui.get_file_path());
    }
    ui.run()?;
    Ok(())
}

fn keep_editor(session: &mut LibraryState, ui: &MainWindow) -> bool {
    let Some(file) = session.active_file.and_then(|id| session.files.get(&id)) else {
        return true;
    };
    if !ui.get_dirty() {
        return true;
    }
    let metadata = &file.metadata;
    let edits = [
        (
            MetadataField::Title,
            ui.get_title_value(),
            metadata.title.clone().unwrap_or_default(),
        ),
        (
            MetadataField::Artist,
            ui.get_artist_value(),
            metadata.artists.join("; "),
        ),
        (
            MetadataField::Album,
            ui.get_album_value(),
            metadata.album.clone().unwrap_or_default(),
        ),
        (
            MetadataField::AlbumArtist,
            ui.get_album_artist_value(),
            metadata.album_artist.clone().unwrap_or_default(),
        ),
        (
            MetadataField::Composer,
            ui.get_composer_value(),
            metadata.composer.clone().unwrap_or_default(),
        ),
        (
            MetadataField::Genre,
            ui.get_genre_value(),
            metadata.genre.join("; "),
        ),
        (
            MetadataField::Year,
            ui.get_year_value(),
            metadata.year.clone().unwrap_or_default(),
        ),
        (
            MetadataField::Track,
            ui.get_track_value(),
            format_pair(metadata.track.as_ref()),
        ),
        (
            MetadataField::Disc,
            ui.get_disc_value(),
            format_pair(metadata.disc.as_ref()),
        ),
        (
            MetadataField::Comment,
            ui.get_comment_value(),
            metadata.comment.clone().unwrap_or_default(),
        ),
    ];
    let changed = edits
        .iter()
        .filter(|(_, entered, previous)| entered.as_str() != previous)
        .map(|(field, entered, _)| (*field, entered.as_str()))
        .collect::<Vec<_>>();
    if let Err(error) = session.edit_file(file.id, &changed) {
        ui.set_status_text(error.to_string().into());
        return false;
    }
    ui.set_dirty(false);
    true
}

fn open_in_editor(
    ui: &MainWindow,
    session: &mut LibraryState,
    open: impl FnOnce(&mut LibraryState) -> OpenReport,
) {
    if !keep_editor(session, ui) {
        return;
    }
    let report = open(session);
    show_active(ui, session);
    set_rows(ui, session);
    let mut message = format!(
        "{} geladen · {} bereits geöffnet · {} Fehler",
        report.added.len(),
        report.skipped.len(),
        report.failed.len()
    );
    if let Some(first) = report.failed.first() {
        message.push_str(&format!(" — {}: {}", first.path.display(), first.message));
    }
    ui.set_status_text(message.into());
}

fn show_save_report(ui: &MainWindow, report: &SaveReport) {
    let mut message = format!(
        "{} gespeichert · {} Fehler",
        report.succeeded.len(),
        report.failed.len()
    );
    if let Some(first) = report.failed.first() {
        message.push_str(&format!(" — {}: {}", first.path.display(), first.message));
    }
    ui.set_status_text(message.into());
}

fn show_active(ui: &MainWindow, session: &LibraryState) {
    if let Some(file) = session.active_file.and_then(|id| session.files.get(&id)) {
        populate_editor(ui, file);
    }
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
    ui.set_active_selected(
        session
            .active_file
            .is_some_and(|id| session.selection.contains(&id)),
    );
    ui.set_can_save_all(session.files.values().any(LibraryFile::has_changes));
    ui.set_can_save_selected(
        session
            .selection
            .iter()
            .any(|id| session.files.get(id).is_some_and(LibraryFile::has_changes)),
    );
    ui.set_can_undo(session.can_undo());
    ui.set_can_redo(session.can_redo());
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
    ui.set_artist_value(file.metadata.artists.join("; ").into());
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
    let cover = preferred_cover(&file.metadata.artwork);
    ui.set_has_cover(cover.is_some());
    if let Some(artwork) = cover.map(|index| &file.metadata.artwork[index]) {
        ui.set_cover_image(slint::Image::load_from_data(&artwork.data, None).unwrap_or_default());
    } else {
        ui.set_cover_image(slint::Image::default());
    }
    ui.set_has_file(true);
    ui.set_dirty(false);
}

fn preferred_cover(artwork: &[Artwork]) -> Option<usize> {
    artwork
        .iter()
        .position(|image| image.picture_type == ArtworkType::FrontCover)
        .or_else(|| (!artwork.is_empty()).then_some(0))
}

fn update_cover(
    ui: &MainWindow,
    session: &mut LibraryState,
    id: mp3tag_core::library::FileId,
    artwork: Vec<Artwork>,
    status: &str,
) {
    match session.edit_artwork(id, artwork) {
        Ok(_) => {
            show_active(ui, session);
            set_rows(ui, session);
            ui.set_status_text(status.into());
        }
        Err(error) => ui.set_status_text(error.to_string().into()),
    }
}

fn clear_editor(ui: &MainWindow) {
    ui.set_has_file(false);
    ui.set_dirty(false);
    ui.set_status_text("Dateien oder Ordner über die Aktionsleiste öffnen".into());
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

fn apply_theme(ui: &MainWindow, theme: Theme) {
    ui.set_appearance(match theme {
        Theme::System => Appearance::System,
        Theme::Light => Appearance::Light,
        Theme::Dark => Appearance::Dark,
    });
}
