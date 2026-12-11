use std::sync::{Arc, Mutex};

use i_slint_backend_testing::{ElementHandle, init_no_event_loop};
use mp3tag_core::ui::MainWindow;

#[test]
fn ui_binds_editor_values_and_emits_save_request() {
    init_no_event_loop();
    let ui = MainWindow::new().expect("create test UI");
    let received = Arc::new(Mutex::new(None));
    let received_by_callback = Arc::clone(&received);

    ui.on_save_requested(move |path, title, artist, album| {
        *received_by_callback.lock().expect("lock callback state") = Some((
            path.to_string(),
            title.to_string(),
            artist.to_string(),
            album.to_string(),
        ));
    });

    ui.set_file_path("example.mp3".into());
    ui.set_title_value("Titel".into());
    ui.set_artist_value("Künstler".into());
    ui.set_album_value("Album".into());
    ui.invoke_save_requested(
        ui.get_file_path(),
        ui.get_title_value(),
        ui.get_artist_value(),
        ui.get_album_value(),
    );

    assert_eq!(
        *received.lock().expect("lock test state"),
        Some((
            "example.mp3".into(),
            "Titel".into(),
            "Künstler".into(),
            "Album".into()
        ))
    );
}

#[test]
fn ui_load_button_is_reachable_through_accessibility_contract() {
    init_no_event_loop();
    let ui = MainWindow::new().expect("create test UI");
    let received = Arc::new(Mutex::new(None));
    let received_by_callback = Arc::clone(&received);

    ui.on_load_requested(move |path| {
        *received_by_callback.lock().expect("lock callback state") = Some(path.to_string());
    });
    ui.set_file_path("library/track.mp3".into());

    let buttons: Vec<_> = ElementHandle::find_by_accessible_label(&ui, "Datei laden").collect();
    assert_eq!(buttons.len(), 1);
    buttons[0].invoke_accessible_default_action();

    assert_eq!(
        *received.lock().expect("lock test state"),
        Some("library/track.mp3".into())
    );
}
