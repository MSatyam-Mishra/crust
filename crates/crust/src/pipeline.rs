//! The platform-independent engine core: build → layout → paint, plus input
//! dispatch (hit testing, taps, hover, scroll, keyboard focus).
//!
//! The windowed runner (`run_app`) and the headless [`WidgetTester`](crate::testing::WidgetTester)
//! both drive a `Pipeline`, so tests exercise exactly the same code as real apps.

use std::rc::Rc;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::framework::{build_root, mark_needs_build, take_needs_build, AppShared, ElementId, MediaQueryData, Widget};
use crate::geometry::{BoxConstraints, Offset, Size};
use crate::input::{KeyEvent, LogicalKey, MouseCursor};
use crate::render::{HitTarget, HitTestResult, MouseHandlers, RenderObject, TapHandlers};

pub(crate) struct Pipeline {
    root: Widget,
    shared: Rc<AppShared>,
    tree: Option<Box<dyn RenderObject>>,
    frame: u64,
    dirty: bool,
    size: Size,
    scale: f32,
    cursor_pos: Option<Offset>,
    hovered: Vec<(ElementId, Rc<MouseHandlers>)>,
    pressed: Option<(ElementId, Rc<TapHandlers>)>,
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
            cursor_pos: None,
            hovered: Vec::new(),
            pressed: None,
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

    /// Rebuilds the widget tree if needed and lays it out for `size` (logical pixels).
    pub fn update(&mut self, size: Size, scale: f32) {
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
        let media = MediaQueryData { size, device_pixel_ratio: scale };
        let mut tree = build_root(&self.shared, self.frame, &self.root, media);
        tree.layout(BoxConstraints::tight(size));
        self.tree = Some(tree);
        // The tree changed under the cursor, so hover state may have changed too.
        self.refresh_hover();
    }

    pub fn paint(&self, canvas: &mut Canvas) {
        canvas.clear(Color(0xFFFF_FFFF));
        if let Some(tree) = &self.tree {
            tree.paint(canvas, Offset::ZERO);
        }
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
        self.refresh_hover();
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
        self.cursor_pos = Some(pos);
        let result = self.hit_test(pos);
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

    /// Scrolls the innermost scrollable under `pos` by `delta` logical pixels.
    pub fn scroll(&mut self, pos: Offset, delta: f32) {
        let result = self.hit_test(pos);
        if let Some(f) = result.entries.iter().find_map(|e| match &e.target {
            HitTarget::Scroll(f) => Some(f.clone()),
            _ => None,
        }) {
            f(delta);
        }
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
