//! # Crust
//!
//! A Flutter-style UI framework for Rust. Crust has its own rendering engine
//! (no webview, no native widgets): it lays out and paints every pixel itself.
//!
//! ```ignore
//! use crust::material::*;
//!
//! fn main() {
//!     run_app(MyApp);
//! }
//!
//! struct MyApp;
//!
//! impl StatelessWidget for MyApp {
//!     fn build(&self, _context: &mut BuildContext) -> Widget {
//!         MaterialApp::new()
//!             .title("Hello")
//!             .home(Scaffold::new().body(Center::new(Text::new("Hello, Crust!"))))
//!             .into_widget()
//!     }
//! }
//! ```
//!
//! * `crust::widgets` — the core widget set (like `package:flutter/widgets.dart`).
//! * `crust::material` — Material Design on top (like `package:flutter/material.dart`).

#[cfg(target_os = "android")]
pub mod android;
pub mod animation;
pub mod assets;
pub mod canvas;
pub mod color;
pub mod decoration;
pub mod devtools;
pub mod dsl;
pub mod framework;
pub mod geometry;
#[cfg(feature = "gpu")]
pub(crate) mod gpu;
pub mod http;
pub mod input;
pub mod material;
pub mod paths;
pub mod picker;
pub mod render;
pub mod semantics;
pub mod services;
pub mod runtime;
pub mod swiftui;
pub mod testing;
pub mod text;
pub mod widgets;
pub mod window;
#[cfg(target_family = "wasm")]
pub mod web;
#[cfg(target_family = "wasm")]
pub use wasm_bindgen;

mod app;
#[cfg(target_os = "android")]
mod ime_android;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod a11y;

static WINDOW_ICON: std::sync::OnceLock<&'static [u8]> = std::sync::OnceLock::new();

/// Sets the window icon from PNG bytes (called by `#[crust::main]` with
/// `linux/icon.png`; on Windows the exe's icon resource is used).
#[doc(hidden)]
pub fn __set_window_icon(png: &'static [u8]) {
    let _ = WINDOW_ICON.set(png);
}

/// Telling the time, in a browser as well as anywhere else.
///
/// WebAssembly in a page has no access to the system clock, so
/// `std::time::Instant::now()` panics there — an app that times anything works
/// on a desktop and a phone and then stops dead in a tab. These are the same
/// types, backed by the page's clock when the app runs in a browser:
///
/// ```no_run
/// use crust::time::{Duration, Instant};
///
/// let started = Instant::now();
/// let _ = started.elapsed() < Duration::from_secs(1);
/// ```
///
/// `Instant` is in the prelude, so `use crust::material::*;` is enough.
pub mod time {
    pub use web_time::{Duration, Instant, SystemTime, SystemTimeError, UNIX_EPOCH};
}

/// Prints a line where the platform shows it.
///
/// `println!` reaches a terminal on a desktop and logcat on a phone, but a
/// browser gives WebAssembly no standard output at all, so anything an app
/// printed in a tab was simply lost. This goes to the browser's console there,
/// and to standard output everywhere else — the same line, whatever the app is
/// running on. [`debug_print!`](crate::debug_print) formats its arguments the
/// way `println!` does.
pub fn debug_print(message: &str) {
    #[cfg(target_family = "wasm")]
    web_sys::console::log_1(&wasm_bindgen::JsValue::from_str(message));
    #[cfg(not(target_family = "wasm"))]
    println!("{message}");
}

/// `println!` for apps that also run in a browser: see [`debug_print`].
#[macro_export]
macro_rules! debug_print {
    ($($arg:tt)*) => {
        $crate::debug_print(&::std::format!($($arg)*))
    };
}

/// Marks the app's entry point: `#[crust::main] fn main() { run_app(MyApp); }`.
/// On Android it also generates the `android_main` entry the OS calls.
pub use crust_macros::main;
pub use runtime::{block_on, compute, delayed, spawn, AsyncSnapshot, ConnectionState, Task};
mod consts;
mod copy_with;
mod pipeline;
pub mod svg_path;

thread_local! {
    static MAX_PIXEL_RATIO: std::cell::Cell<f32> = const { std::cell::Cell::new(f32::INFINITY) };
}

/// Caps how many real pixels a frame is rasterised into, per logical pixel.
///
/// A phone reports a device pixel ratio of 3, which is nine times as many
/// pixels as a ratio of 1 — and the default renderer rasterises all of them on
/// the CPU, for the whole surface, every frame. A full-screen page at 3 is
/// roughly three million pixels a frame, which a phone cannot do sixty times a
/// second.
///
/// Capping at 2 cuts that by more than half. What is drawn is then scaled back
/// up by the window or the browser, and at a phone's pixel density the
/// difference is very hard to see — far harder than the difference between
/// thirty frames a second and sixty.
///
/// ```no_run
/// crust::set_max_pixel_ratio(2.0);
/// ```
///
/// Uncapped by default, because sharpness is the right default for a desktop
/// app and the cost there is small.
pub fn set_max_pixel_ratio(ratio: f32) {
    MAX_PIXEL_RATIO.with(|r| r.set(ratio));
}

pub fn max_pixel_ratio() -> f32 {
    MAX_PIXEL_RATIO.with(|r| r.get())
}
/// What the surface is cleared to before each frame. See
/// [`set_surface_color`](pipeline::set_surface_color).
pub use pipeline::{set_surface_color, surface_color};
