use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use mp3tag_core::app::EditorState;
use mp3tag_core::ui::MainWindow;
use slint::ComponentHandle;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ui = MainWindow::new()?;
    let state: Rc<RefCell<Option<EditorState>>> = Rc::new(RefCell::new(None));

    {
        let state = Rc::clone(&state);
        let weak_ui = ui.as_weak();
        ui.on_load_requested(move |path| {
            let Some(ui) = weak_ui.upgrade() else {
                return;
            };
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
                    ui.set_has_file(true);
                    ui.set_dirty(false);
                    ui.set_status_text("Datei geladen".into());
                    *state.borrow_mut() = Some(loaded);
                }
                Err(error) => {
                    *state.borrow_mut() = None;
                    ui.set_has_file(false);
                    ui.set_dirty(false);
                    ui.set_current_file_name("Keine Datei ausgewählt".into());
                    ui.set_format_label("—".into());
                    ui.set_title_value("".into());
                    ui.set_artist_value("".into());
                    ui.set_album_value("".into());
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
