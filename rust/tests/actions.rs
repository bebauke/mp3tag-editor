#[path = "../src/actions.rs"]
mod actions;

use actions::{Action, ActionContext, ActionRegistry, Modifiers, Shortcut};

#[test]
fn default_registry_contains_all_p0_p1_actions_and_unique_shortcuts() {
    let registry = ActionRegistry::new();

    assert_eq!(registry.all().len(), 13);
    assert!(registry.validate().is_ok());
    assert_eq!(
        registry
            .by_shortcut(Shortcut::ctrl('o'))
            .map(|item| item.action),
        Some(Action::OpenFiles)
    );
    assert_eq!(
        registry
            .by_shortcut(Shortcut::ctrl_shift('t'))
            .map(|item| item.action),
        Some(Action::TagsFromFilename)
    );
    assert_eq!(
        registry.get(Action::Undo).and_then(|item| item.shortcut),
        None
    );
}

#[test]
fn shortcuts_are_typed_and_normalized() {
    let shortcut = Shortcut::new(Modifiers::CTRL_SHIFT, 'f');

    assert_eq!(shortcut.key, 'F');
    assert_eq!(shortcut.to_string(), "Ctrl+Shift+F");
    assert_eq!(
        serde_json::to_string(&shortcut).unwrap(),
        r#"{"modifiers":{"ctrl":true,"shift":true,"alt":false,"meta":false},"key":"F"}"#
    );
}

#[test]
fn availability_changes_with_editor_state() {
    let registry = ActionRegistry::new();
    let empty = ActionContext::empty();
    let dirty = ActionContext {
        has_files: true,
        has_selection: true,
        dirty: true,
        can_undo: true,
        can_redo: false,
    };

    assert!(!registry.get(Action::Save).unwrap().is_enabled(empty));
    assert!(!registry.get(Action::Undo).unwrap().is_enabled(empty));
    assert!(registry.get(Action::Save).unwrap().is_enabled(dirty));
    assert!(registry.get(Action::Cluster).unwrap().is_enabled(dirty));
    assert!(registry.get(Action::Undo).unwrap().is_enabled(dirty));
    assert!(!registry.get(Action::Redo).unwrap().is_enabled(dirty));
    assert!(registry.get(Action::Filter).unwrap().is_enabled(dirty));
    let enabled = registry.enabled(dirty).collect::<Vec<_>>();
    assert!(enabled.contains(&Action::Save));
    assert!(!enabled.contains(&Action::Redo));
}
