//! Platform-independent input types.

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
