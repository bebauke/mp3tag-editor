//! Typed application actions and their keyboard shortcuts.
//!
//! The registry deliberately contains no UI or command-dispatch code.  It
//! describes which actions exist, how they are invoked, and when they are
//! available for the current editor state.

use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

/// An action exposed by the application command palette and shortcut handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum Action {
    OpenFiles,
    OpenFolder,
    Save,
    Quit,
    FileBrowser,
    Filter,
    Lookup,
    Cluster,
    Refresh,
    TagsFromFilename,
    Info,
    Undo,
    Redo,
}

/// Modifier keys used by an [`Shortcut`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl Modifiers {
    pub const NONE: Self = Self {
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    };

    pub const CTRL: Self = Self {
        ctrl: true,
        ..Self::NONE
    };

    pub const CTRL_SHIFT: Self = Self {
        ctrl: true,
        shift: true,
        ..Self::NONE
    };
}

/// A normalized, typed keyboard shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Shortcut {
    pub modifiers: Modifiers,
    pub key: char,
}

impl Shortcut {
    pub const fn new(modifiers: Modifiers, key: char) -> Self {
        Self {
            modifiers,
            key: key.to_ascii_uppercase(),
        }
    }

    pub const fn ctrl(key: char) -> Self {
        Self::new(Modifiers::CTRL, key)
    }

    pub const fn ctrl_shift(key: char) -> Self {
        Self::new(Modifiers::CTRL_SHIFT, key)
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifiers.ctrl {
            formatter.write_str("Ctrl+")?;
        }
        if self.modifiers.shift {
            formatter.write_str("Shift+")?;
        }
        if self.modifiers.alt {
            formatter.write_str("Alt+")?;
        }
        if self.modifiers.meta {
            formatter.write_str("Meta+")?;
        }
        write!(formatter, "{}", self.key)
    }
}

/// The application facts used by action activation predicates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActionContext {
    pub has_files: bool,
    pub has_selection: bool,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
}

impl ActionContext {
    pub const fn empty() -> Self {
        Self {
            has_files: false,
            has_selection: false,
            dirty: false,
            can_undo: false,
            can_redo: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Availability {
    Always,
    HasFiles,
    HasSelection,
    DirtyFile,
    CanUndo,
    CanRedo,
}

impl Availability {
    const fn enabled(self, context: ActionContext) -> bool {
        match self {
            Self::Always => true,
            Self::HasFiles => context.has_files,
            Self::HasSelection => context.has_selection,
            Self::DirtyFile => context.has_files && context.dirty,
            Self::CanUndo => context.can_undo,
            Self::CanRedo => context.can_redo,
        }
    }
}

/// Metadata for one registered action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionDefinition {
    pub action: Action,
    pub shortcut: Option<Shortcut>,
    availability: Availability,
}

impl ActionDefinition {
    pub const fn is_enabled(&self, context: ActionContext) -> bool {
        self.availability.enabled(context)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RegistryError {
    #[error("duplicate action: {0:?}")]
    DuplicateAction(Action),
    #[error("shortcut {shortcut} is assigned to both {first:?} and {second:?}")]
    DuplicateShortcut {
        shortcut: Shortcut,
        first: Action,
        second: Action,
    },
}

/// The complete P0/P1 action registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionRegistry {
    definitions: Vec<ActionDefinition>,
}

impl Default for ActionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionRegistry {
    pub fn new() -> Self {
        Self {
            definitions: vec![
                definition(
                    Action::OpenFiles,
                    Some(Shortcut::ctrl('O')),
                    Availability::Always,
                ),
                definition(
                    Action::OpenFolder,
                    Some(Shortcut::ctrl('E')),
                    Availability::Always,
                ),
                definition(
                    Action::Save,
                    Some(Shortcut::ctrl('S')),
                    Availability::DirtyFile,
                ),
                definition(
                    Action::Quit,
                    Some(Shortcut::ctrl('Q')),
                    Availability::Always,
                ),
                definition(
                    Action::FileBrowser,
                    Some(Shortcut::ctrl('B')),
                    Availability::Always,
                ),
                definition(
                    Action::Filter,
                    Some(Shortcut::ctrl_shift('F')),
                    Availability::HasFiles,
                ),
                definition(
                    Action::Lookup,
                    Some(Shortcut::ctrl('L')),
                    Availability::HasFiles,
                ),
                definition(
                    Action::Cluster,
                    Some(Shortcut::ctrl('U')),
                    Availability::HasSelection,
                ),
                definition(
                    Action::Refresh,
                    Some(Shortcut::ctrl('R')),
                    Availability::HasFiles,
                ),
                definition(
                    Action::TagsFromFilename,
                    Some(Shortcut::ctrl_shift('T')),
                    Availability::HasSelection,
                ),
                definition(
                    Action::Info,
                    Some(Shortcut::ctrl('I')),
                    Availability::HasSelection,
                ),
                definition(Action::Undo, None, Availability::CanUndo),
                definition(Action::Redo, None, Availability::CanRedo),
            ],
        }
    }

    pub fn validate(&self) -> Result<(), RegistryError> {
        for (index, definition) in self.definitions.iter().enumerate() {
            if self.definitions[..index]
                .iter()
                .any(|other| other.action == definition.action)
            {
                return Err(RegistryError::DuplicateAction(definition.action));
            }
            if let Some(shortcut) = definition.shortcut
                && let Some(other) = self.definitions[..index]
                    .iter()
                    .find(|other| other.shortcut == Some(shortcut))
            {
                return Err(RegistryError::DuplicateShortcut {
                    shortcut,
                    first: other.action,
                    second: definition.action,
                });
            }
        }
        Ok(())
    }

    pub fn all(&self) -> &[ActionDefinition] {
        &self.definitions
    }

    pub fn get(&self, action: Action) -> Option<&ActionDefinition> {
        self.definitions
            .iter()
            .find(|definition| definition.action == action)
    }

    pub fn by_shortcut(&self, shortcut: Shortcut) -> Option<&ActionDefinition> {
        self.definitions
            .iter()
            .find(|definition| definition.shortcut == Some(shortcut))
    }

    pub fn enabled(&self, context: ActionContext) -> impl Iterator<Item = Action> + '_ {
        self.definitions
            .iter()
            .filter(move |definition| definition.is_enabled(context))
            .map(|definition| definition.action)
    }
}

const fn definition(
    action: Action,
    shortcut: Option<Shortcut>,
    availability: Availability,
) -> ActionDefinition {
    ActionDefinition {
        action,
        shortcut,
        availability,
    }
}
