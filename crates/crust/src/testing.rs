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

use std::time::Duration;

use crate::canvas::Canvas;
use crate::framework::IntoWidget;
use crate::geometry::{Offset, Rect, Size};
use crate::input::{KeyEvent, LogicalKey};
use crate::pipeline::Pipeline;

/// One frame of virtual time, at the 60 fps the engine targets.
const FRAME_SECONDS: f32 = 1.0 / 60.0;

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
        // Tests own the animation clock, so a slow machine can never change
        // how far an animation has progressed.
        crate::animation::set_manual_clock(true);
        // Tests must not read or overwrite the real clipboard of whoever runs them.
        crate::services::set_isolated(true);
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

    /// Rebuilds, lays out and paints one frame, without advancing animations.
    /// Rebuilds are repeated until the tree stops dirtying itself.
    pub fn pump(&mut self) {
        for _ in 0..16 {
            let _ = self.pipeline.update(self.size, self.scale);
            if !self.pipeline.needs_frame() {
                break;
            }
        }
        self.canvas.record_text();
        self.pipeline.paint(&mut self.canvas);
        self.texts = self.canvas.take_text_log();
    }

    /// What the app tells a screen reader about the last frame it painted.
    ///
    /// Turns the description on the first time it is asked for, and paints once
    /// more so there is something to return.
    pub fn semantics(&mut self) -> std::rc::Rc<crate::semantics::Node> {
        if !crate::semantics::enabled() {
            crate::semantics::set_enabled(true);
            self.pump();
        }
        crate::semantics::tree().expect("a painted frame describes itself")
    }

    /// Marks the tree for rebuild, as `set_state` does. Useful for measuring
    /// what a rebuild costs, or for driving one by hand.
    pub fn mark_dirty(&mut self) {
        crate::framework::mark_needs_build();
    }

    /// Rebuilds and lays out, without painting. Returns whether anything
    /// actually needed building — a frame that changes nothing does not.
    pub fn rebuild(&mut self) -> bool {
        self.pipeline.update(self.size, self.scale)
    }

    /// Paints the tree as it stands, without rebuilding it.
    pub fn repaint(&mut self) {
        self.canvas.record_text();
        self.pipeline.paint(&mut self.canvas);
        self.texts = self.canvas.take_text_log();
    }

    /// Advances animations by `duration` in 16 ms frames, like Flutter's
    /// `tester.pump(duration)`. Animation time is virtual, so the result does
    /// not depend on how fast the machine running the test is.
    pub fn pump_for(&mut self, duration: Duration) {
        let mut left = duration.as_secs_f32();
        while left > 0.0 {
            let step = left.min(FRAME_SECONDS);
            crate::animation::advance(step);
            left -= step;
            self.pump();
        }
    }

    /// Pumps frames until no animation is running — Flutter's `pumpAndSettle`.
    ///
    /// Panics if animations are still running after 10 seconds of virtual time,
    /// which usually means something is repeating forever.
    pub fn pump_and_settle(&mut self) {
        for _ in 0..(10.0 / FRAME_SECONDS) as u32 {
            if !crate::animation::any_animating() {
                self.pump();
                return;
            }
            self.pump_for(Duration::from_secs_f32(FRAME_SECONDS));
        }
        panic!("pump_and_settle() timed out: an animation is still running after 10s");
    }

    /// Runs pending futures (network requests, timers, pickers) until they all
    /// finish, pumping frames in between — the async equivalent of
    /// [`pump`](WidgetTester::pump).
    ///
    /// Panics if they are still running after `timeout`.
    pub fn settle_async(&mut self, timeout: std::time::Duration) {
        let deadline = web_time::Instant::now() + timeout;
        loop {
            crate::runtime::poll_ready();
            self.pump();
            if crate::runtime::pending_tasks() == 0 {
                return;
            }
            if web_time::Instant::now() >= deadline {
                panic!("{} future(s) were still running after {timeout:?}", crate::runtime::pending_tasks());
            }
            crate::runtime::wait_for_wake(std::time::Duration::from_millis(10));
        }
    }

    /// Pumps frames until `condition` holds (e.g. until a network image appears).
    ///
    /// Panics if it never does within `timeout`.
    pub fn wait_for(&mut self, timeout: std::time::Duration, mut condition: impl FnMut(&WidgetTester) -> bool) {
        let deadline = web_time::Instant::now() + timeout;
        loop {
            crate::runtime::poll_ready();
            self.pump();
            if condition(self) {
                return;
            }
            if web_time::Instant::now() >= deadline {
                panic!("the condition was still false after {timeout:?}; visible texts: {:?}", self.texts());
            }
            crate::runtime::wait_for_wake(std::time::Duration::from_millis(10));
        }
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

    /// Sends a key with Shift held, for extending a selection.
    pub fn send_key_with_shift(&mut self, key: LogicalKey) {
        self.pipeline.key(&KeyEvent { key, text: None, ctrl: false, shift: true, alt: false, meta: false });
        self.pump();
    }

    /// Presses the system back button — Android's gesture, and the browser's
    /// back. It is not an ordinary key: it unfocuses whatever had focus, then
    /// goes to whoever registered a back handler, which is how a dialog closes
    /// before the page under it pops.
    ///
    /// Returns whether anything took it. `false` is what closes the app.
    pub fn press_back(&mut self) -> bool {
        let handled = self.pipeline.back();
        self.pump();
        handled
    }

    /// Sends a key with Ctrl (Cmd on macOS) held — Ctrl+Home and the rest,
    /// which [`WidgetTester::send_shortcut`] cannot reach because they are not
    /// characters.
    pub fn send_key_with_ctrl(&mut self, key: LogicalKey) {
        self.pipeline.key(&KeyEvent { key, text: None, ctrl: true, shift: false, alt: false, meta: false });
        self.pump();
    }

    /// Sends Ctrl (Cmd on macOS) plus a character, such as `"c"` for copy.
    pub fn send_shortcut(&mut self, character: &str) {
        self.pipeline.key(&KeyEvent {
            key: LogicalKey::Character(character.to_string()),
            text: Some(character.to_string()),
            ctrl: true,
            shift: false,
            alt: false,
            meta: false,
        });
        self.pump();
    }

    /// Presses the pointer without releasing it, so a drag can follow.
    pub fn press_at(&mut self, position: Offset) {
        self.pipeline.pointer_move(Some(position));
        self.pipeline.pointer_down(position);
        self.pump();
    }

    /// Moves the pointer while it is pressed (a drag).
    pub fn drag_to(&mut self, position: Offset) {
        self.pipeline.pointer_move(Some(position));
        self.pump();
    }

    /// Releases a press started with [`WidgetTester::press_at`].
    pub fn release_at(&mut self, position: Offset) {
        self.pipeline.pointer_up(position);
        self.pump();
    }

    /// Presses twice in quick succession, which selects a word in text.
    pub fn double_tap_at(&mut self, position: Offset) {
        self.tap_at(position);
        self.tap_at(position);
    }

    /// Presses three times, which selects everything in a text field.
    pub fn triple_tap_at(&mut self, position: Offset) {
        self.tap_at(position);
        self.tap_at(position);
        self.tap_at(position);
    }

    /// Bounds of the first painted text run exactly equal to `text`.
    pub fn find_text(&self, text: &str) -> Option<Rect> {
        self.texts.iter().find(|(t, _)| t == text).map(|(_, r)| *r)
    }

    pub fn has_text(&self, text: &str) -> bool {
        self.find_text(text).is_some()
    }

    /// The names of the painting commands the last frame records for the GPU
    /// backend, such as `Rect`, `Glyphs` or `PushClip`.
    ///
    /// This is what the Vello backend replays, so tests can check that widgets
    /// record what they paint even on machines without a GPU.
    pub fn display_list_summary(&mut self) -> Vec<String> {
        let (width, height) = (self.size.width.ceil() as u32, self.size.height.ceil() as u32);
        let mut canvas = crate::canvas::Canvas::recording(width, height, self.scale);
        self.pipeline.paint(&mut canvas);
        canvas.take_display_list().iter().map(|c| c.name().to_string()).collect()
    }

    /// The size of the test surface, in logical pixels.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Every text run painted in the last frame, top to bottom.
    pub fn texts(&self) -> Vec<String> {
        self.texts.iter().map(|(t, _)| t.clone()).collect()
    }

    /// Whether any animation is still running (what `pump_and_settle` waits for).
    pub fn is_animating(&self) -> bool {
        crate::animation::any_animating()
    }

    pub fn window_title(&self) -> Option<String> {
        self.pipeline.window_title()
    }

    /// The colour of one pixel of the last frame, at a position in logical
    /// pixels — for tests about what actually reached the screen, such as
    /// whether something was clipped.
    pub fn pixel(&self, at: Offset) -> crate::color::Color {
        self.canvas.pixel(at)
    }

    /// Saves the last frame as a PNG (useful for golden tests).
    pub fn screenshot(&self, path: impl AsRef<std::path::Path>) -> Result<(), String> {
        self.canvas.save_png(path)
    }
}
