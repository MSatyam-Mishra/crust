//! The platform-independent engine core: build → layout → paint, plus input
//! dispatch (hit testing, taps, hover, scroll, keyboard focus).
//!
//! The windowed runner (`run_app`) and the headless [`WidgetTester`](crate::testing::WidgetTester)
//! both drive a `Pipeline`, so tests exercise exactly the same code as real apps.

use std::rc::Rc;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::framework::{build_root, mark_needs_build, take_needs_build, AppShared, ElementId, MediaQueryData, Widget};
use crate::geometry::{Axis, BoxConstraints, EdgeInsets, Offset, Size};
use crate::input::{KeyEvent, LogicalKey, MouseCursor};
use crate::render::{HitTarget, HitTestResult, MouseHandlers, RenderObject, TapHandlers, TextSelectionHandlers};

/// The color the display list clears to, used as the GPU backend's base color.
#[cfg(feature = "gpu")]
pub(crate) fn background_color(commands: &[crate::canvas::Command]) -> Color {
    commands
        .iter()
        .find_map(|c| match c {
            crate::canvas::Command::Clear(color) => Some(*color),
            _ => None,
        })
        .unwrap_or(Color(0xFFFF_FFFF))
}

pub(crate) struct Pipeline {
    root: Widget,
    shared: Rc<AppShared>,
    tree: Option<Box<dyn RenderObject>>,
    frame: u64,
    dirty: bool,
    size: Size,
    scale: f32,
    safe_area: EdgeInsets,
    /// The refresh rate of the display this window is on.
    refresh_rate: f32,
    cursor_pos: Option<Offset>,
    hovered: Vec<(ElementId, Rc<MouseHandlers>)>,
    pressed: Option<(ElementId, Rc<TapHandlers>)>,
    /// The text being selected by dragging, if the pointer is down on some.
    text_drag: Option<(ElementId, Rc<TextSelectionHandlers>)>,
    /// Whether the pointer is currently down, so moves can be told from hovers.
    pointer_is_down: bool,
    /// Where and when the last press landed, for detecting double and triple clicks.
    last_click: Option<(std::time::Instant, Offset, u32)>,
    cursor: MouseCursor,
}

impl Pipeline {
    pub fn new(root: Widget) -> Self {
        Pipeline {
            root,
            shared: AppShared::new(),
            tree: None,
            frame: 0,
            dirty: true,
            size: Size::ZERO,
            scale: 1.0,
            safe_area: EdgeInsets::ZERO,
            refresh_rate: 60.0,
            cursor_pos: None,
            hovered: Vec::new(),
            pressed: None,
            text_drag: None,
            pointer_is_down: false,
            last_click: None,
            cursor: MouseCursor::Basic,
        }
    }

    /// Whether a new frame must be built (state changed or no tree yet).
    pub fn needs_frame(&mut self) -> bool {
        if take_needs_build() {
            self.dirty = true;
        }
        self.dirty || self.tree.is_none()
    }

    pub fn window_title(&self) -> Option<String> {
        self.shared.window_title.borrow().clone()
    }

    pub fn cursor(&self) -> MouseCursor {
        self.cursor
    }

    pub fn cursor_position(&self) -> Option<Offset> {
        self.cursor_pos
    }

    /// Sets the display refresh rate exposed as `MediaQuery.refreshRate`.
    pub fn set_refresh_rate(&mut self, rate: f32) {
        if (rate - self.refresh_rate).abs() > 0.5 {
            self.refresh_rate = rate;
            self.dirty = true;
        }
    }

    /// Sets the system-UI insets exposed as `MediaQuery.padding`.
    pub fn set_safe_area(&mut self, padding: EdgeInsets) {
        if padding != self.safe_area {
            self.safe_area = padding;
            self.dirty = true;
        }
    }

    /// Rebuilds the widget tree if needed and lays it out for `size` (logical pixels).
    pub fn update(&mut self, size: Size, scale: f32) {
        // Tools connected to the control port run their commands here, on the
        // UI thread.
        crate::devtools::poll_commands();
        // A hot restart drops every state object and rebuilds from the root.
        if crate::devtools::take_hot_restart() {
            self.shared.clear_states();
            self.dirty = true;
        }
        // Advance animations first: a running controller dirties the tree, so
        // the rebuild below paints the new frame of the animation.
        if crate::animation::tick_frame() {
            crate::runtime::request_animation_frame();
        }
        if size != self.size || scale != self.scale {
            self.size = size;
            self.scale = scale;
            self.dirty = true;
        }
        if !self.needs_frame() {
            return;
        }
        self.dirty = false;
        self.frame += 1;
        crate::devtools::begin_build();
        let media = MediaQueryData {
            size,
            device_pixel_ratio: scale,
            padding: self.safe_area,
            refresh_rate: self.refresh_rate,
        };
        let mut tree = build_root(&self.shared, self.frame, &self.root, media);
        tree.layout(BoxConstraints::tight(size));
        crate::devtools::end_build();
        self.tree = Some(tree);
        // The tree changed under the cursor, so hover state may have changed too.
        self.refresh_hover();
    }

    pub fn paint(&self, canvas: &mut Canvas) {
        let started = std::time::Instant::now();
        crate::devtools::begin_frame();
        canvas.clear(Color(0xFFFF_FFFF));
        if let Some(tree) = &self.tree {
            tree.paint(canvas, Offset::ZERO);
        }
        crate::devtools::paint_overlays(canvas, self.size);
        crate::devtools::end_frame(started.elapsed());
    }

    fn hit_test(&self, position: Offset) -> HitTestResult {
        let mut result = HitTestResult::default();
        if let Some(tree) = &self.tree {
            tree.hit_test(position, &mut result);
        }
        result
    }

    pub fn pointer_move(&mut self, position: Option<Offset>) {
        self.cursor_pos = position;
        // Dragging across text extends the selection rather than hovering.
        if let (Some(pos), true) = (position, self.pointer_is_down) {
            if let Some((id, handlers)) = self.text_drag.clone() {
                let hit = self.hit_test(pos);
                let index = hit.entries.iter().find_map(|e| match &e.target {
                    HitTarget::Text(index, _) if e.id == id => Some(*index),
                    _ => None,
                });
                if let Some(index) = index {
                    (handlers.on_select_extend)(index);
                }
            }
        }
        self.refresh_hover();
    }

    /// How many presses in a row landed at roughly the same spot: 1, 2 or 3.
    fn click_count(&mut self, pos: Offset) -> u32 {
        const DOUBLE_CLICK_TIME: std::time::Duration = std::time::Duration::from_millis(400);
        const DOUBLE_CLICK_SLOP: f32 = 4.0;
        let now = std::time::Instant::now();
        let count = match self.last_click {
            Some((at, at_pos, n))
                if now.duration_since(at) < DOUBLE_CLICK_TIME && (pos - at_pos).distance() < DOUBLE_CLICK_SLOP =>
            {
                n % 3 + 1
            }
            _ => 1,
        };
        self.last_click = Some((now, pos, count));
        count
    }

    fn refresh_hover(&mut self) {
        let entries: Vec<(ElementId, Rc<MouseHandlers>)> = match self.cursor_pos {
            Some(pos) => self
                .hit_test(pos)
                .entries
                .into_iter()
                .filter_map(|e| match e.target {
                    HitTarget::Mouse(h) => Some((e.id, h)),
                    _ => None,
                })
                .collect(),
            None => Vec::new(),
        };
        for (id, h) in &self.hovered {
            if !entries.iter().any(|(nid, _)| nid == id) {
                if let Some(cb) = &h.on_exit {
                    cb();
                }
            }
        }
        for (id, h) in &entries {
            if !self.hovered.iter().any(|(oid, _)| oid == id) {
                if let Some(cb) = &h.on_enter {
                    cb();
                }
            }
        }
        self.cursor = entries
            .iter()
            .map(|(_, h)| h.cursor)
            .find(|c| *c != MouseCursor::Defer)
            .unwrap_or(MouseCursor::Basic);
        self.hovered = entries;
    }

    pub fn pointer_down(&mut self, pos: Offset) {
        if crate::devtools::flags().inspector {
            crate::devtools::select_at(pos);
            return;
        }
        self.cursor_pos = Some(pos);
        self.pointer_is_down = true;
        let result = self.hit_test(pos);
        let clicks = self.click_count(pos);
        self.text_drag = result.entries.iter().find_map(|e| match &e.target {
            HitTarget::Text(index, handlers) => {
                (handlers.on_select_start)(*index, clicks);
                Some((e.id, handlers.clone()))
            }
            _ => None,
        });
        let focus = result.entries.iter().find(|e| matches!(e.target, HitTarget::Focus)).map(|e| e.id);
        if self.shared.focused.get() != focus {
            self.shared.focused.set(focus);
            mark_needs_build();
        }
        let tap = result.entries.iter().find_map(|e| match &e.target {
            HitTarget::Tap(h) => Some((e.id, h.clone())),
            _ => None,
        });
        if let Some((id, handlers)) = tap {
            if let Some(cb) = &handlers.on_tap_down {
                cb();
            }
            self.pressed = Some((id, handlers));
        }
    }

    pub fn pointer_up(&mut self, pos: Offset) {
        self.cursor_pos = Some(pos);
        self.pointer_is_down = false;
        self.text_drag = None;
        let Some((id, old)) = self.pressed.take() else { return };
        let result = self.hit_test(pos);
        let current = result.entries.iter().find_map(|e| match &e.target {
            HitTarget::Tap(h) if e.id == id => Some(h.clone()),
            _ => None,
        });
        match current {
            Some(h) => {
                if let Some(cb) = &h.on_tap_up {
                    cb();
                }
                if let Some(cb) = &h.on_tap {
                    cb();
                }
            }
            None => {
                if let Some(cb) = &old.on_tap_cancel {
                    cb();
                }
            }
        }
    }

    /// Abandons the current press (e.g. a touch that turned into a scroll drag).
    pub fn cancel_press(&mut self) {
        self.pointer_is_down = false;
        self.text_drag = None;
        if let Some((_, handlers)) = self.pressed.take() {
            if let Some(cb) = &handlers.on_tap_cancel {
                cb();
            }
        }
    }

    /// Scrolls the innermost scrollable under `pos` by `delta` logical pixels.
    /// The delta's dominant axis picks the scrollable; if nothing scrolls along
    /// that axis, the innermost scrollable takes the dominant component instead
    /// (so a mouse wheel still moves a horizontal-only list).
    pub fn scroll(&mut self, pos: Offset, delta: Offset) {
        let (axis, amount) =
            if delta.dx.abs() > delta.dy.abs() { (Axis::Horizontal, delta.dx) } else { (Axis::Vertical, delta.dy) };
        if amount == 0.0 {
            return;
        }
        let result = self.hit_test(pos);
        type Scrollable = (Axis, Rc<dyn Fn(f32)>);
        let scrollables: Vec<Scrollable> = result
            .entries
            .iter()
            .filter_map(|e| match &e.target {
                HitTarget::Scroll(a, f) => Some((*a, f.clone())),
                _ => None,
            })
            .collect();
        let target = scrollables.iter().find(|(a, _)| *a == axis).or(scrollables.first());
        if let Some((_, f)) = target {
            f(amount);
        }
    }

    /// Whether a widget currently has keyboard focus.
    pub fn has_focus(&self) -> bool {
        self.shared.focused.get().is_some()
    }

    /// Handles the system back button. Returns `false` if nothing could go back.
    pub fn back(&mut self) -> bool {
        if self.shared.focused.get().is_some() {
            self.shared.focused.set(None);
            mark_needs_build();
            return true;
        }
        let handler = self.shared.back_handler.borrow().clone();
        handler.map(|h| h()).unwrap_or(false)
    }

    /// Delivers a key press to the focused widget. Escape clears focus.
    pub fn key(&mut self, event: &KeyEvent) {
        if event.key == LogicalKey::Escape {
            self.shared.focused.set(None);
            mark_needs_build();
            return;
        }
        let Some(focused) = self.shared.focused.get() else { return };
        let handler = self.shared.key_handlers.borrow().get(&focused).cloned();
        if let Some(h) = handler {
            h(event);
        }
    }
}
