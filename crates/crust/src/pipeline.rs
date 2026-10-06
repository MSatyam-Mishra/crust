//! The platform-independent engine core: build → layout → paint, plus input
//! dispatch (hit testing, taps, hover, scroll, keyboard focus).
//!
//! The windowed runner (`run_app`) and the headless [`WidgetTester`](crate::testing::WidgetTester)
//! both drive a `Pipeline`, so tests exercise exactly the same code as real apps.

use std::rc::Rc;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::framework::{
    build_root, mark_needs_build, rebuild_dirty, sweep_elements, take_needs_build, AppShared, ElementId,
    MediaQueryData, Widget,
};
use crate::geometry::{Axis, BoxConstraints, EdgeInsets, Offset, Size};
use crate::input::{KeyEvent, LogicalKey, MouseCursor};
use crate::render::{HitTarget, HitTestResult, MouseHandlers, RenderObject, TapHandlers, TextSelectionHandlers};

thread_local! {
    static SURFACE: std::cell::Cell<Color> = const { std::cell::Cell::new(Color(0xFFFF_FFFF)) };
}

/// What the surface is cleared to before a frame is drawn. White by default.
///
/// It is what shows wherever the app has not painted — including the outermost
/// pixel, which an app does not always cover: a window whose size is not a
/// whole number of device pixels leaves a sliver at the edge, and against
/// white that reads as a one-pixel border drawn around the whole app. A dark
/// app should set this to its own background, and then there is nothing to
/// see whether it covers that pixel or not.
///
/// ```no_run
/// # use crust::widgets::*;
/// crust::set_surface_color(Color(0xFF05_1416));
/// ```
pub fn set_surface_color(color: Color) {
    SURFACE.with(|s| s.set(color));
}

pub fn surface_color() -> Color {
    SURFACE.with(|s| s.get())
}

/// The color the display list clears to, used as the GPU backend's base color.
#[cfg(feature = "gpu")]
pub(crate) fn background_color(commands: &[crate::canvas::Command]) -> Color {
    commands
        .iter()
        .find_map(|c| match c {
            crate::canvas::Command::Clear(color) => Some(*color),
            _ => None,
        })
        .unwrap_or_else(surface_color)
}

/// Each app (each window) gets its own root identity, so element ids from one
/// window can never be mistaken for another's.
fn next_root_id() -> ElementId {
    use std::cell::Cell;
    thread_local! {
        static NEXT: Cell<u64> = const { Cell::new(1) };
    }
    ElementId(NEXT.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    }))
}

pub(crate) struct Pipeline {
    root: Widget,
    shared: Rc<AppShared>,
    tree: Option<Box<dyn RenderObject>>,
    frame: u64,
    /// The identity of this app's root. Windows in one process get different
    /// ones, so two windows showing the same widgets never share elements.
    root_id: ElementId,
    /// Everything must be built again (the size changed, or the fonts did).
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
    /// The scrollbar being dragged, where the pointer took hold of it, and how
    /// far the content had been scrolled by the time it did.
    bar_drag: Option<(Rc<crate::render::ScrollBar>, f32, f32)>,
    /// Where the dragged scrollbar has put the content so far.
    bar_offset: f32,
    /// Whether the pointer is currently down, so moves can be told from hovers.
    pointer_is_down: bool,
    /// Where and when the last press landed, for detecting double and triple clicks.
    last_click: Option<(web_time::Instant, Offset, u32)>,
    cursor: MouseCursor,
}

impl Pipeline {
    pub fn new(root: Widget) -> Self {
        Pipeline {
            root,
            shared: AppShared::new(),
            tree: None,
            frame: 0,
            root_id: next_root_id(),
            dirty: true,
            size: Size::ZERO,
            scale: 1.0,
            safe_area: EdgeInsets::ZERO,
            refresh_rate: 60.0,
            cursor_pos: None,
            hovered: Vec::new(),
            pressed: None,
            text_drag: None,
            bar_drag: None,
            bar_offset: 0.0,
            pointer_is_down: false,
            last_click: None,
            cursor: MouseCursor::Basic,
        }
    }

    /// Whether a new frame must be built (something changed, or there is no
    /// tree yet).
    pub fn needs_frame(&mut self) -> bool {
        if take_needs_build() {
            self.dirty = true;
        }
        self.dirty || self.tree.is_none() || self.shared.has_dirty()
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
    /// Rebuilds and lays out if anything changed. Returns whether it did — a
    /// frame that changed nothing does not have to be painted again.
    pub fn update(&mut self, size: Size, scale: f32) -> bool {
        // Tools connected to the control port run their commands here, on the
        // UI thread.
        crate::devtools::poll_commands();
        // A hot restart drops every state object and rebuilds from the root.
        if crate::devtools::take_hot_restart() {
            self.shared.clear_states();
            self.dirty = true;
        }
        // Advance animations first: a running controller rebuilds whatever
        // reads it, so the rebuild below paints the new frame of the animation.
        if crate::animation::tick_frame() {
            crate::runtime::request_animation_frame();
        }
        // Anything that asked for a rebuild from outside a build — an animation
        // whose value changed, a future that finished — is picked up here.
        for id in crate::framework::take_dirty_elements() {
            self.shared.mark_dirty(id);
        }
        if size != self.size || scale != self.scale {
            self.size = size;
            self.scale = scale;
            self.dirty = true;
        }
        if !self.needs_frame() {
            return false;
        }
        let rebuild_everything = self.dirty || self.tree.is_none();
        self.dirty = false;
        self.frame += 1;
        crate::devtools::begin_build();
        let media = MediaQueryData {
            size,
            device_pixel_ratio: scale,
            padding: self.safe_area,
            refresh_rate: self.refresh_rate,
        };
        if rebuild_everything {
            self.shared.key_handlers.borrow_mut().clear();
            self.tree = Some(build_root(&self.shared, self.frame, &self.root, media, self.root_id));
        } else {
            // Only the widgets that called `set_state` are built again; they
            // are spliced into the tree that is already there.
            rebuild_dirty(&self.shared, self.frame);
        }
        if let Some(tree) = &mut self.tree {
            tree.layout(BoxConstraints::tight(size));
        }
        sweep_elements(&self.shared);
        // So that a tool asking "what should survive a reload?" gets an answer
        // from the tree as it is now.
        if crate::devtools::wants_saved_state() {
            let saved = self.shared.save_states();
            crate::devtools::set_saved_state(serde_json::to_value(saved).unwrap_or_default());
        }
        crate::devtools::end_build();
        // The tree changed under the cursor, so hover state may have changed too.
        self.refresh_hover();
        true
    }

    pub fn paint(&self, canvas: &mut Canvas) {
        let started = web_time::Instant::now();
        crate::devtools::begin_frame();
        // Describing the frame rides along with painting it: the same walk
        // already knows what is where.
        crate::semantics::begin_frame();
        canvas.clear(surface_color());
        if let Some(tree) = &self.tree {
            tree.paint(canvas, Offset::ZERO);
        }
        crate::semantics::end_frame(self.size);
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
        if let (Some(pos), Some((bar, grabbed_at, offset_then))) = (position, self.bar_drag.clone()) {
            // Where the thumb has been dragged to decides where the content
            // is, so the two cannot drift apart however far the pointer goes.
            let moved = bar.along(pos) - grabbed_at;
            let target = (offset_then + moved * bar.pixels_per_thumb_pixel()).clamp(0.0, bar.max_scroll);
            let applied = self.bar_offset;
            if (target - applied).abs() > 0.01 {
                (bar.scroll_by)(target - applied);
                self.bar_offset = target;
            }
            self.refresh_hover();
            return;
        }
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
        let now = web_time::Instant::now();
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
        if self.grab_scrollbar(&result, pos) {
            return;
        }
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
        if self.bar_drag.take().is_some() {
            return;
        }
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

    /// Takes hold of a scrollbar the press landed on. A press on the thumb
    /// drags it from where it was caught; a press on the track behind it brings
    /// the thumb to the pointer first, so a click on the bar goes there.
    fn grab_scrollbar(&mut self, result: &HitTestResult, pos: Offset) -> bool {
        let found = result.entries.iter().find_map(|e| match &e.target {
            HitTarget::ScrollBar(local, bar) if bar.bar.contains(*local) => Some((*local, bar.clone())),
            _ => None,
        });
        let Some((local, bar)) = found else { return false };
        let mut offset = bar.offset;
        let mut grabbed_at = bar.along(pos);
        if !bar.thumb.contains(local) {
            let jump = (bar.along(local) - bar.thumb_middle()) * bar.pixels_per_thumb_pixel();
            let target = (offset + jump).clamp(0.0, bar.max_scroll);
            (bar.scroll_by)(target - offset);
            offset = target;
            grabbed_at = bar.along(pos);
        }
        self.bar_offset = offset;
        self.bar_drag = Some((bar, grabbed_at, offset));
        true
    }

    /// Abandons the current press (e.g. a touch that turned into a scroll drag).
    pub fn cancel_press(&mut self) {
        self.pointer_is_down = false;
        self.text_drag = None;
        self.bar_drag = None;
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
    #[allow(dead_code)]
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

    /// Delivers what an input method did to the focused text field. Returns
    /// false when nothing has focus, so the platform can stop asking.
    pub fn ime(&mut self, event: &crate::input::ImeEvent) -> bool {
        let Some(focused) = self.shared.focused.get() else { return false };
        let handler = self.shared.ime_handlers.borrow().get(&focused).and_then(|h| h.upgrade());
        match handler {
            Some(handler) => {
                handler(event);
                mark_needs_build();
                true
            }
            None => false,
        }
    }

    /// Whether a text field has focus, so the platform can offer its keyboard.
    pub fn wants_input_method(&self) -> bool {
        let Some(focused) = self.shared.focused.get() else { return false };
        self.shared.ime_handlers.borrow().get(&focused).is_some_and(|h| h.strong_count() > 0)
    }

    /// Delivers a key press to the focused widget. Escape clears focus.
    pub fn key(&mut self, event: &KeyEvent) {
        if event.key == LogicalKey::Escape {
            self.shared.focused.set(None);
            mark_needs_build();
            return;
        }
        let Some(focused) = self.shared.focused.get() else { return };
        let handler = self.shared.key_handlers.borrow().get(&focused).and_then(|h| h.upgrade());
        if let Some(h) = handler {
            h(event);
        }
    }
}
