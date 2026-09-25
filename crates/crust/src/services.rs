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

// ---------------------------------------------------------------------------
// Opening a link
// ---------------------------------------------------------------------------

thread_local! {
    /// What the last [`launch_url`] was asked to open, when the app is
    /// isolated. A test can then check the link without a browser opening on
    /// whoever is running it.
    static LAUNCHED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Every URL [`launch_url`] was given since the last [`clear_launched`], for
/// tests. Only recorded while the app is isolated, which the widget tester
/// turns on.
pub fn launched_urls() -> Vec<String> {
    LAUNCHED.with(|l| l.borrow().clone())
}

/// Forgets what [`launched_urls`] would report.
pub fn clear_launched() {
    LAUNCHED.with(|l| l.borrow_mut().clear());
}

/// Whether `url` is one worth handing to the platform.
///
/// A link in someone else's README is not to be trusted with whatever the
/// platform would do with `file:` or `javascript:`, so only the three schemes
/// a link in prose is ever meant to use get through.
fn is_safe(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"].iter().any(|scheme| lower.starts_with(scheme))
}

/// Opens `url` in whatever the platform opens links with — the browser on a
/// desktop, a new tab in one, the system handler on a phone.
///
/// Returns whether it was handed over. `false` means the URL was refused
/// (anything but `http`, `https` or `mailto`) or the platform would not take
/// it; either way nothing happens, so a caller can say so rather than leaving
/// a link that silently does nothing.
///
/// ```no_run
/// use crust::services::launch_url;
///
/// launch_url("https://crustpack.store");
/// ```
pub fn launch_url(url: &str) -> bool {
    if !is_safe(url) {
        return false;
    }
    if isolated() {
        LAUNCHED.with(|l| l.borrow_mut().push(url.to_string()));
        return true;
    }
    open(url)
}

#[cfg(target_family = "wasm")]
fn open(url: &str) -> bool {
    // `_blank` with `noopener`: the page opened must not be able to reach back
    // through `window.opener` to the one that opened it.
    web_sys::window()
        .and_then(|w| w.open_with_url_and_target_and_features(url, "_blank", "noopener,noreferrer").ok())
        .is_some()
}

#[cfg(target_os = "android")]
fn open(url: &str) -> bool {
    crate::android::open_url(url)
}

#[cfg(not(any(target_family = "wasm", target_os = "android")))]
fn open(url: &str) -> bool {
    // Each desktop has its own opener, and none of them is `sh -c`: the URL
    // goes in as an argument so nothing in it can become a command.
    let (program, args): (&str, &[&str]) = if cfg!(target_os = "windows") {
        // `start` is a shell built-in; `cmd /C start "" <url>` is the way to
        // reach it, and the empty string is the window title `start` expects.
        ("cmd", &["/C", "start", ""])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    std::process::Command::new(program)
        .args(args)
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok()
}
