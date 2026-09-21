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

/// Marks the app's entry point: `#[crust::main] fn main() { run_app(MyApp); }`.
/// On Android it also generates the `android_main` entry the OS calls.
pub use crust_macros::main;
pub use runtime::{block_on, compute, delayed, spawn, AsyncSnapshot, ConnectionState, Task};
mod consts;
mod copy_with;
mod pipeline;
