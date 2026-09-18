//! Headless widget testing, like Flutter's `flutter_test`.
//!
//! ```ignore
//! use crust::material::*;
//! use crust::testing::WidgetTester;
//!
//! #[test]
//! fn counter_increments() {
//!     let mut tester = WidgetTester::new(MyApp);
//!     assert!(tester.has_text("0"));
//!     tester.tap_at(Offset::new(376.0, 716.0));
//!     assert!(tester.has_text("1"));
//! }
//! ```
//!
//! The tester drives the same engine pipeline as a real window — build,
//! layout, paint, hit testing and input dispatch — without opening a window.

use crate::canvas::Canvas;
use crate::framework::IntoWidget;
use crate::geometry::{Offset, Rect, Size};
use crate::input::{KeyEvent, LogicalKey};
use crate::pipeline::Pipeline;

pub struct WidgetTester {
    pipeline: Pipeline,
    size: Size,
    scale: f32,
    canvas: Canvas,
    texts: Vec<(String, Rect)>,
}

impl WidgetTester {
    /// Pumps `app` into a 420×760 logical-pixel test surface.
    pub fn new<M>(app: impl IntoWidget<M>) -> Self {
        Self::with_size(app, Size::new(420.0, 760.0))
    }

    pub fn with_size<M>(app: impl IntoWidget<M>, size: Size) -> Self {
        let scale = 1.0;
        let mut tester = WidgetTester {
            pipeline: Pipeline::new(app.into_widget()),
            size,
            scale,
            canvas: Canvas::new(size.width.ceil() as u32, size.height.ceil() as u32, scale),
            texts: Vec::new(),
        };
        tester.pump();
        tester
    }

    /// Simulates system UI insets (status bar, gesture bar), exposed as `MediaQuery.padding`.
    pub fn set_safe_area(&mut self, padding: crate::geometry::EdgeInsets) {
        self.pipeline.set_safe_area(padding);
        self.pump();
    }

    /// Rebuilds, lays out and paints until the tree is stable (Flutter's `pumpAndSettle`).
    pub fn pump(&mut self) {
        for _ in 0..16 {
            self.pipeline.update(self.size, self.scale);
            if !self.pipeline.needs_frame() {
                break;
            }
        }
        self.canvas.record_text();
        self.pipeline.paint(&mut self.canvas);
        self.texts = self.canvas.take_text_log();
    }

    /// Taps at a position in logical pixels.
    pub fn tap_at(&mut self, position: Offset) {
        self.pipeline.pointer_move(Some(position));
        self.pipeline.pointer_down(position);
        self.pump();
        self.pipeline.pointer_up(position);
        self.pump();
    }

    /// Taps the center of the first painted text run equal to `text`.
    ///
    /// Panics if no such text is visible.
    pub fn tap_text(&mut self, text: &str) {
        let rect = self.find_text(text).unwrap_or_else(|| panic!("no text '{text}' found; visible texts: {:?}", self.texts()));
        self.tap_at(rect.center());
    }

    /// Moves the (virtual) mouse, triggering hover enter/exit.
    pub fn hover(&mut self, position: Offset) {
        self.pipeline.pointer_move(Some(position));
        self.pump();
    }

    /// Scrolls the scrollable under `position` by `delta` logical pixels.
    pub fn scroll_at(&mut self, position: Offset, delta: f32) {
        self.pipeline.scroll(position, Offset::new(0.0, delta));
        self.pump();
    }

    /// Scrolls horizontally by `delta` logical pixels (like a shift+wheel or a sideways swipe).
    pub fn scroll_horizontally_at(&mut self, position: Offset, delta: f32) {
        self.pipeline.scroll(position, Offset::new(delta, 0.0));
        self.pump();
    }

    /// Types `text` into the focused widget, one key press per character.
    pub fn enter_text(&mut self, text: &str) {
        for c in text.chars() {
            self.pipeline.key(&KeyEvent {
                key: LogicalKey::Character(c.to_string()),
                text: Some(c.to_string()),
                ctrl: false,
                shift: false,
                alt: false,
                meta: false,
            });
        }
        self.pump();
    }

    pub fn send_key(&mut self, key: LogicalKey) {
        self.pipeline.key(&KeyEvent { key, text: None, ctrl: false, shift: false, alt: false, meta: false });
        self.pump();
    }

    /// Bounds of the first painted text run exactly equal to `text`.
    pub fn find_text(&self, text: &str) -> Option<Rect> {
        self.texts.iter().find(|(t, _)| t == text).map(|(_, r)| *r)
    }

    pub fn has_text(&self, text: &str) -> bool {
        self.find_text(text).is_some()
    }

    /// Every text run painted in the last frame, top to bottom.
    pub fn texts(&self) -> Vec<String> {
        self.texts.iter().map(|(t, _)| t.clone()).collect()
    }

    pub fn window_title(&self) -> Option<String> {
        self.pipeline.window_title()
    }

    /// Saves the last frame as a PNG (useful for golden tests).
    pub fn screenshot(&self, path: impl AsRef<std::path::Path>) -> Result<(), String> {
        self.canvas.save_png(path)
    }
}
