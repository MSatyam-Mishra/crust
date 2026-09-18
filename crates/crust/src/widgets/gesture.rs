//! Pointer input widgets: GestureDetector and MouseRegion.

use std::rc::Rc;

use crate::canvas::Canvas;
use crate::framework::{BuildContext, ElementId, IntoWidget, RenderObjectWidget, VoidCallback, Widget};
use crate::geometry::{BoxConstraints, Offset, Size};
use crate::input::MouseCursor;
use crate::render::{HitTarget, HitTestResult, MouseHandlers, RenderObject, TapHandlers};

/// How a gesture detector behaves during hit testing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HitTestBehavior {
    /// Only receive events when a child is hit.
    #[default]
    DeferToChild,
    /// Receive events anywhere inside the bounds, blocking targets behind.
    Opaque,
    /// Receive events anywhere inside the bounds, still letting targets behind receive them.
    Translucent,
}

/// Detects taps on its child.
pub struct GestureDetector {
    child: Widget,
    on_tap: Option<VoidCallback>,
    on_tap_down: Option<VoidCallback>,
    on_tap_up: Option<VoidCallback>,
    on_tap_cancel: Option<VoidCallback>,
    behavior: HitTestBehavior,
}

impl GestureDetector {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        GestureDetector {
            child: child.into_widget(),
            on_tap: None,
            on_tap_down: None,
            on_tap_up: None,
            on_tap_cancel: None,
            behavior: HitTestBehavior::DeferToChild,
        }
    }

    pub fn on_tap(mut self, f: impl Fn() + 'static) -> Self {
        self.on_tap = Some(Rc::new(f));
        self
    }

    pub fn on_tap_down(mut self, f: impl Fn() + 'static) -> Self {
        self.on_tap_down = Some(Rc::new(f));
        self
    }

    pub fn on_tap_up(mut self, f: impl Fn() + 'static) -> Self {
        self.on_tap_up = Some(Rc::new(f));
        self
    }

    pub fn on_tap_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_tap_cancel = Some(Rc::new(f));
        self
    }

    pub fn behavior(mut self, behavior: HitTestBehavior) -> Self {
        self.behavior = behavior;
        self
    }

    pub(crate) fn on_tap_opt(mut self, f: Option<VoidCallback>) -> Self {
        self.on_tap = f;
        self
    }
}

impl RenderObjectWidget for GestureDetector {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let handlers = TapHandlers {
            on_tap: self.on_tap.clone(),
            on_tap_down: self.on_tap_down.clone(),
            on_tap_up: self.on_tap_up.clone(),
            on_tap_cancel: self.on_tap_cancel.clone(),
        };
        Box::new(RenderGestureDetector {
            id: cx.element_id(),
            handlers: Rc::new(handlers),
            behavior: self.behavior,
            child: cx.build_child(0, &self.child),
        })
    }
}

struct RenderGestureDetector {
    id: ElementId,
    handlers: Rc<TapHandlers>,
    behavior: HitTestBehavior,
    child: Box<dyn RenderObject>,
}

impl RenderObject for RenderGestureDetector {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.child.layout(c)
    }
    fn size(&self) -> Size {
        self.child.size()
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        self.child.paint(canvas, offset);
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if !self.size().contains(position) {
            return false;
        }
        let hit_child = self.child.hit_test(position, result);
        let hit = hit_child || self.behavior != HitTestBehavior::DeferToChild;
        if hit {
            result.add(self.id, HitTarget::Tap(self.handlers.clone()));
        }
        hit_child || self.behavior == HitTestBehavior::Opaque
    }
}

/// Tracks the mouse entering/leaving its child and sets the cursor.
pub struct MouseRegion {
    child: Widget,
    on_enter: Option<VoidCallback>,
    on_exit: Option<VoidCallback>,
    cursor: MouseCursor,
}

impl MouseRegion {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        MouseRegion { child: child.into_widget(), on_enter: None, on_exit: None, cursor: MouseCursor::Defer }
    }

    pub fn on_enter(mut self, f: impl Fn() + 'static) -> Self {
        self.on_enter = Some(Rc::new(f));
        self
    }

    pub fn on_exit(mut self, f: impl Fn() + 'static) -> Self {
        self.on_exit = Some(Rc::new(f));
        self
    }

    pub fn cursor(mut self, cursor: MouseCursor) -> Self {
        self.cursor = cursor;
        self
    }
}

impl RenderObjectWidget for MouseRegion {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let handlers = MouseHandlers { on_enter: self.on_enter.clone(), on_exit: self.on_exit.clone(), cursor: self.cursor };
        Box::new(RenderMouseRegion {
            id: cx.element_id(),
            handlers: Rc::new(handlers),
            child: cx.build_child(0, &self.child),
        })
    }
}

struct RenderMouseRegion {
    id: ElementId,
    handlers: Rc<MouseHandlers>,
    child: Box<dyn RenderObject>,
}

impl RenderObject for RenderMouseRegion {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.child.layout(c)
    }
    fn size(&self) -> Size {
        self.child.size()
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        self.child.paint(canvas, offset);
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if !self.size().contains(position) {
            return false;
        }
        self.child.hit_test(position, result);
        result.add(self.id, HitTarget::Mouse(self.handlers.clone()));
        true
    }
}
