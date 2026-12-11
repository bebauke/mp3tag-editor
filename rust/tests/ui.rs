use std::sync::{Arc, Mutex};
use std::time::Duration;

use i_slint_backend_testing::{
    ElementHandle, TestingBackend, TestingBackendOptions, init_no_event_loop, mock_elapsed_time,
};
use mp3tag_core::ui::{Appearance, MainWindow};
use slint::{ComponentHandle, PhysicalSize};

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
    ui.set_active_selected(true);
    ui.set_dirty(true);
    ElementHandle::find_by_accessible_label(&ui, "Auswahl speichern")
        .next()
        .expect("save button in the right sidebar")
        .invoke_accessible_default_action();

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
fn theme_switch_repaints_window_without_losing_editor_values() {
    let backend = TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        renderer_name: Some("software".into()),
        ..TestingBackendOptions::default()
    });
    slint::platform::set_platform(Box::new(backend)).expect("set software backend");
    let ui = MainWindow::new().expect("create test UI");
    ui.window().set_size(PhysicalSize::new(1000, 680));
    ui.set_has_file(true);
    ui.set_title_value("Unveränderter Titel".into());
    ui.show().expect("show test window");

    let brightness = |appearance| {
        ui.set_appearance(appearance);
        mock_elapsed_time(Duration::from_millis(250));
        let frame = ui.window().take_snapshot().expect("render theme");
        let pixels = frame.as_slice();
        let bright = pixels
            .iter()
            .filter(|pixel| pixel.r > 210 && pixel.g > 210 && pixel.b > 210)
            .count();
        let dark = pixels
            .iter()
            .filter(|pixel| pixel.r < 65 && pixel.g < 65 && pixel.b < 65)
            .count();
        (bright, dark, pixels.len())
    };

    let (bright, _, total) = brightness(Appearance::Light);
    assert!(bright > total / 2, "light theme is predominantly light");
    let (_, dark, total) = brightness(Appearance::Dark);
    assert!(dark > total / 2, "dark theme is predominantly dark");
    assert_eq!(ui.get_title_value(), "Unveränderter Titel");
}

#[test]
fn settings_combo_passes_dark_theme_to_save_callback() {
    init_no_event_loop();
    let ui = MainWindow::new().expect("create test UI");
    ui.set_settings_visible(true);
    ui.set_settings_theme_index(2);
    let chosen = std::rc::Rc::new(std::cell::Cell::new(None));
    ui.on_settings_saved({
        let chosen = chosen.clone();
        move |_, _, theme| chosen.set(Some(theme))
    });

    assert!(
        ElementHandle::find_by_accessible_label(&ui, "Darstellung")
            .next()
            .is_some()
    );
    ElementHandle::find_by_accessible_label(&ui, "Darstellung speichern")
        .next()
        .expect("settings save button")
        .invoke_accessible_default_action();

    assert_eq!(chosen.get(), Some(2));
    assert!(!ui.get_settings_visible());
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
