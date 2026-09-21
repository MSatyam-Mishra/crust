//! Driving a scrollable from outside it — Flutter's `ScrollController`.
//!
//! A controller is made by whoever owns the widget, handed to the scrollable,
//! and then knows where it is and can move it:
//!
//! ```ignore
//! struct FeedState { scroll: ScrollController }
//!
//! // in build:
//! ListView::new(rows).controller(self.scroll.clone())
//!
//! // anywhere:
//! self.scroll.jump_to(0.0);                                    // to the top
//! self.scroll.animate_to(self.scroll.max_scroll_extent(),      // to the end
//!     Duration::from_millis(300), Curve::EaseOut);
//! println!("{} of {}", self.scroll.offset(), self.scroll.max_scroll_extent());
//! ```

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use crate::animation::{AnimationController, Curve};

/// Where a scrollable is, and how to move it.
///
/// Cloning gives another handle to the same position, so a controller can be
/// kept in a `State` and handed to a widget in `build`.
#[derive(Clone, Default)]
pub struct ScrollController {
    inner: Rc<Inner>,
}

#[derive(Default)]
struct Inner {
    /// Shared with the scrollable, which reads it every time it lays out.
    offset: Rc<Cell<f32>>,
    /// The furthest this can scroll, from the last layout.
    max: Cell<f32>,
    /// How much of the content is visible, from the last layout.
    viewport: Cell<f32>,
    /// Whether a scrollable is using this controller right now.
    attached: Cell<bool>,
    /// How the scrollable is told that the offset moved under it.
    notify: RefCell<Option<Rc<dyn Fn()>>>,
    listeners: RefCell<Vec<Rc<dyn Fn()>>>,
    /// The animation behind `animate_to`, kept so it can be stopped.
    animation: RefCell<Option<AnimationController>>,
}

impl ScrollController {
    pub fn new() -> ScrollController {
        ScrollController::default()
    }

    /// Where the scrollable is: how far its content has moved, in logical
    /// pixels, from the start.
    pub fn offset(&self) -> f32 {
        self.inner.offset.get()
    }

    /// The furthest it can scroll. Zero when everything fits.
    pub fn max_scroll_extent(&self) -> f32 {
        self.inner.max.get()
    }

    /// How much of the content is on screen, along the scroll axis.
    pub fn viewport_extent(&self) -> f32 {
        self.inner.viewport.get()
    }

    /// Whether a scrollable is using this controller. Reading a position
    /// before the first frame gives zero, so this says whether to believe it.
    pub fn has_clients(&self) -> bool {
        self.inner.attached.get()
    }

    /// Moves there at once.
    pub fn jump_to(&self, offset: f32) {
        self.stop();
        self.set_offset(offset);
    }

    /// Moves there over `duration`, following `curve`.
    pub fn animate_to(&self, offset: f32, duration: Duration, curve: Curve) {
        self.stop();
        let from = self.offset();
        let to = offset.clamp(0.0, self.max_scroll_extent().max(0.0));
        if (to - from).abs() < 0.5 || duration.is_zero() {
            self.set_offset(to);
            return;
        }
        let controller = AnimationController::new(duration);
        let me = self.clone();
        let animation = controller.curved(curve);
        controller.add_listener(move || {
            let t = animation.value();
            me.set_offset(from + (to - from) * t);
        });
        controller.forward();
        *self.inner.animation.borrow_mut() = Some(controller);
    }

    /// Stops an `animate_to` part way.
    pub fn stop(&self) {
        if let Some(animation) = self.inner.animation.borrow_mut().take() {
            animation.dispose();
        }
    }

    /// Back to the start.
    pub fn scroll_to_start(&self) {
        self.jump_to(0.0);
    }

    /// To the very end.
    pub fn scroll_to_end(&self) {
        self.jump_to(self.max_scroll_extent());
    }

    /// Called whenever the position changes, however it changed — a finger, a
    /// wheel, or this controller.
    pub fn add_listener(&self, listener: impl Fn() + 'static) {
        self.inner.listeners.borrow_mut().push(Rc::new(listener));
    }

    // --- used by the scrollables themselves ---------------------------------

    /// The cell the scrollable keeps its position in, so both see the same
    /// number without copying it back and forth.
    pub(crate) fn position(&self) -> Rc<Cell<f32>> {
        self.inner.offset.clone()
    }

    /// Called by a scrollable as it builds: how to make it rebuild, and where
    /// it has got to.
    pub(crate) fn attach(&self, notify: Rc<dyn Fn()>) {
        self.inner.attached.set(true);
        *self.inner.notify.borrow_mut() = Some(notify);
    }

    /// Called by a scrollable after it lays out.
    pub(crate) fn set_metrics(&self, max: f32, viewport: f32) {
        self.inner.max.set(max.max(0.0));
        self.inner.viewport.set(viewport.max(0.0));
    }

    /// Called by a scrollable when the user moved it.
    pub(crate) fn report_offset(&self) {
        self.notify_listeners();
    }

    fn set_offset(&self, offset: f32) {
        let max = self.inner.max.get().max(0.0);
        let clamped = offset.clamp(0.0, max);
        if (clamped - self.inner.offset.get()).abs() < f32::EPSILON {
            return;
        }
        self.inner.offset.set(clamped);
        if let Some(notify) = self.inner.notify.borrow().clone() {
            notify();
        }
        self.notify_listeners();
    }

    fn notify_listeners(&self) {
        let listeners = self.inner.listeners.borrow().clone();
        for listener in listeners {
            listener();
        }
    }
}

impl std::fmt::Debug for ScrollController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScrollController")
            .field("offset", &self.offset())
            .field("max_scroll_extent", &self.max_scroll_extent())
            .finish()
    }
}
