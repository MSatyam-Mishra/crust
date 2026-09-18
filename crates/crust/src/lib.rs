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

pub mod assets;
pub mod canvas;
pub mod color;
pub mod decoration;
pub mod dsl;
pub mod framework;
pub mod geometry;
pub mod input;
pub mod material;
pub mod render;
pub mod swiftui;
pub mod testing;
pub mod text;
pub mod widgets;

mod app;
mod consts;
mod pipeline;
