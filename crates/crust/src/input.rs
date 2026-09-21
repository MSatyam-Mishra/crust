//! Platform-independent input types.

/// What an input method — a phone keyboard, a Chinese or Japanese IME, a
/// handwriting panel — is doing to the focused text field.
///
/// Composing text is not settled yet: it is shown underlined and replaced by
/// whatever the input method does next, until it commits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeEvent {
    /// Replace what is being composed. `cursor` is where the caret goes,
    /// counted from the start of `text` (Android's `newCursorPosition`).
    Compose { text: String, cursor: i32 },
    /// Settle the composition, or insert text when nothing was being composed.
    Commit(String),
    /// Delete characters either side of the caret.
    DeleteSurrounding { before: usize, after: usize },
    /// Stop composing and leave the text as it is.
    Finish,
}

/// A keyboard key press delivered to the focused widget.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyEvent {
    pub key: LogicalKey,
    /// Text produced by this key press, if any.
    pub text: Option<String>,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogicalKey {
    Character(String),
    Backspace,
    Delete,
    Enter,
    Tab,
    Escape,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    /// The system back button / gesture (Android).
    Back,
    Other,
}

/// Mouse cursor shapes, named after Flutter's `SystemMouseCursors`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseCursor {
    /// Let a widget further down the tree decide.
    #[default]
    Defer,
    Basic,
    Click,
    Text,
    Forbidden,
    Grab,
}

/// Flutter-style alias: `SystemMouseCursors::Click`.
pub type SystemMouseCursors = MouseCursor;
