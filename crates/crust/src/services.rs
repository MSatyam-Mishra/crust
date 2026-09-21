//! Platform services — the equivalent of `package:flutter/services.dart`.
//!
//! Right now this is the system [`Clipboard`].

use std::cell::{Cell, RefCell};

thread_local! {
    /// What this app last put on the clipboard. It is the source of truth on
    /// platforms with no system clipboard behind it (Android without an
    /// activity, headless tests), and a fast path everywhere else.
    static LOCAL: RefCell<Option<String>> = const { RefCell::new(None) };
    /// When set, the OS clipboard is left alone entirely.
    static ISOLATED: Cell<bool> = const { Cell::new(false) };
}

/// Keeps the clipboard inside this process, so tests never read or overwrite
/// whatever the person running them has copied. The widget tester turns it on.
pub(crate) fn set_isolated(isolated: bool) {
    ISOLATED.with(|i| i.set(isolated));
    LOCAL.with(|l| *l.borrow_mut() = None);
}

fn isolated() -> bool {
    ISOLATED.with(|i| i.get())
}

/// Reads and writes the system clipboard, like Flutter's `Clipboard`.
///
/// ```ignore
/// Clipboard::set_data("hello");
/// assert_eq!(Clipboard::get_data().as_deref(), Some("hello"));
/// ```
///
/// Calls are synchronous. Flutter's API is asynchronous because it hops the
/// platform channel; Crust talks to the OS directly, so there is nothing to
/// await.
pub struct Clipboard;

impl Clipboard {
    /// Puts `text` on the clipboard — Flutter's `Clipboard.setData`.
    pub fn set_data(text: impl Into<String>) {
        let text = text.into();
        LOCAL.with(|l| *l.borrow_mut() = Some(text.clone()));
        if !isolated() {
            set_system(&text);
        }
    }

    /// The clipboard's current text — Flutter's `Clipboard.getData`.
    ///
    /// Returns `None` when the clipboard is empty or holds something that is
    /// not text.
    pub fn get_data() -> Option<String> {
        if isolated() {
            return LOCAL.with(|l| l.borrow().clone());
        }
        match get_system() {
            Some(text) => {
                LOCAL.with(|l| *l.borrow_mut() = Some(text.clone()));
                Some(text)
            }
            // Nothing readable from the OS: fall back to what this app copied.
            None => LOCAL.with(|l| l.borrow().clone()),
        }
    }

    /// Whether there is anything to paste.
    pub fn has_data() -> bool {
        Self::get_data().is_some_and(|t| !t.is_empty())
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn set_system(text: &str) {
    // A failure here is not worth interrupting the app for: the in-process
    // copy still works, so copy-and-paste inside the app keeps going.
    #[cfg(any(target_family = "wasm", target_os = "ios"))]
    let _ = text;
    #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
    if let Ok(mut clipboard) = arboard::Clipboard::new() {
        let _ = clipboard.set_text(text.to_string());
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn get_system() -> Option<String> {
    #[cfg(any(target_family = "wasm", target_os = "ios"))]
    return None;
    #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
    arboard::Clipboard::new().ok()?.get_text().ok()
}

#[cfg(target_os = "android")]
fn set_system(text: &str) {
    crate::android::set_clipboard(text);
}

#[cfg(target_os = "android")]
fn get_system() -> Option<String> {
    crate::android::get_clipboard()
}

#[cfg(target_os = "ios")]
fn set_system(_text: &str) {}

#[cfg(target_os = "ios")]
fn get_system() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_copied_can_be_pasted() {
        set_isolated(true);
        assert_eq!(Clipboard::get_data(), None, "an isolated clipboard starts empty");
        Clipboard::set_data("crust");
        assert_eq!(Clipboard::get_data().as_deref(), Some("crust"));
        assert!(Clipboard::has_data());
    }

    #[test]
    fn copying_twice_keeps_the_newer_text() {
        set_isolated(true);
        Clipboard::set_data("first");
        Clipboard::set_data("second");
        assert_eq!(Clipboard::get_data().as_deref(), Some("second"));
    }

    #[test]
    fn an_empty_clipboard_has_no_data() {
        set_isolated(true);
        Clipboard::set_data("");
        assert!(!Clipboard::has_data());
    }
}
