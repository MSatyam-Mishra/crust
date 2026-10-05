//! [`Overlay`]: things drawn over the whole app.
//!
//! A dialog, a sheet, a menu or a tooltip is not part of the page that opened
//! it — it has to escape whatever clip, scroll view or column that page is
//! made of and sit above everything. That is what an overlay is for: one place
//! near the root that anything deeper can put a widget into.
//!
//! ```no_run
//! use crust::material::*;
//!
//! # fn demo(context: &mut BuildContext) {
//! let overlay = Overlay::of(context);
//! let entry = overlay.insert(|_cx| {
//!     Center::new(Text::new("over everything")).into_widget()
//! });
//! // later
//! entry.remove();
//! # }
//! ```
//!
//! `MaterialApp` puts one above its navigator, so a dialog covers the page and
//! survives a push. An app that builds its own root adds one itself.
//!
//! An entry fills the whole overlay, so it decides where it sits: `Center` for
//! a dialog, `Align` for a sheet along one edge. Entries are painted in the
//! order they were inserted, so the newest is on top.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::framework::{
    mark_needs_build, BuildContext, IntoWidget, ReadContext, RenderObjectWidget, State, StateContext, StatefulWidget,
    Widget,
};
use crate::render::RenderObject;

use super::basic::{Builder, Provider};
use super::layout::{Stack, StackFit};

/// Identifies one entry, so it can be taken out again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OverlayId(u64);

type EntryBuilder = Rc<dyn Fn(&mut BuildContext) -> Widget>;

#[derive(Clone)]
struct Entry {
    id: OverlayId,
    builder: EntryBuilder,
}

/// A handle to one thing in the overlay. Keep it for as long as what it put
/// there should stay, and call [`OverlayEntry::remove`] to take it away.
///
/// Dropping the handle does **not** remove the entry: a handle stored in a
/// `State` is dropped and rebuilt constantly, and a dialog that closed itself
/// on every rebuild would be no use.
#[derive(Clone)]
pub struct OverlayEntry {
    id: OverlayId,
    overlay: OverlayState,
}

impl OverlayEntry {
    pub fn id(&self) -> OverlayId {
        self.id
    }

    /// Takes it out. Returns whether it was still there.
    pub fn remove(&self) -> bool {
        self.overlay.remove(self.id)
    }

    /// Whether it is still showing.
    pub fn is_showing(&self) -> bool {
        self.overlay.entries.borrow().iter().any(|e| e.id == self.id)
    }
}

/// A handle to an overlay's contents. Cheap to clone and safe to move into a
/// callback — this is what [`Overlay::of`] hands back.
#[derive(Clone)]
pub struct OverlayState {
    entries: Rc<RefCell<Vec<Entry>>>,
    next: Rc<Cell<u64>>,
}

impl OverlayState {
    fn new() -> OverlayState {
        OverlayState { entries: Rc::new(RefCell::new(Vec::new())), next: Rc::new(Cell::new(1)) }
    }

    /// Puts a widget over the app, on top of anything already there.
    pub fn insert<W, M>(&self, builder: impl Fn(&mut BuildContext) -> W + 'static) -> OverlayEntry
    where
        W: IntoWidget<M>,
        M: 'static,
    {
        let id = OverlayId(self.next.get());
        self.next.set(self.next.get() + 1);
        let builder: EntryBuilder = Rc::new(move |cx| builder(cx).into_widget());
        self.entries.borrow_mut().push(Entry { id, builder });
        mark_needs_build();
        OverlayEntry { id, overlay: self.clone() }
    }

    /// Removes one entry. Returns whether it was there.
    pub fn remove(&self, id: OverlayId) -> bool {
        let mut entries = self.entries.borrow_mut();
        let before = entries.len();
        entries.retain(|e| e.id != id);
        let removed = entries.len() != before;
        drop(entries);
        if removed {
            mark_needs_build();
        }
        removed
    }

    /// Removes the topmost entry — what the back button and the Escape key
    /// should do. Returns whether there was one.
    pub fn pop(&self) -> bool {
        let popped = self.entries.borrow_mut().pop().is_some();
        if popped {
            mark_needs_build();
        }
        popped
    }

    /// Removes everything.
    pub fn clear(&self) {
        if !self.entries.borrow().is_empty() {
            self.entries.borrow_mut().clear();
            mark_needs_build();
        }
    }

    /// How many things are showing.
    pub fn len(&self) -> usize {
        self.entries.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Holds a stack of widgets drawn over its child. See the
/// [module documentation](self).
pub struct Overlay {
    child: Widget,
}

impl Overlay {
    pub fn new<M>(child: impl IntoWidget<M>) -> Overlay {
        Overlay { child: child.into_widget() }
    }

    /// The nearest overlay — Flutter's `Overlay.of(context)`.
    ///
    /// Panics if there is none, because a caller that wanted to show a dialog
    /// has nowhere to put it and should hear about that rather than silently
    /// do nothing.
    pub fn of(context: &impl ReadContext) -> OverlayState {
        Self::maybe_of(context).expect(
            "Overlay::of() was called with a context that has no Overlay above it. \
             MaterialApp provides one; an app that builds its own root wraps it in `Overlay::new(..)`.",
        )
    }

    /// The nearest overlay, or `None` where there is none.
    pub fn maybe_of(context: &impl ReadContext) -> Option<OverlayState> {
        context.read::<OverlayState>().map(|o| (*o).clone())
    }
}

pub struct OverlayHost {
    handle: OverlayState,
}

impl StatefulWidget for Overlay {
    type State = OverlayHost;
    fn create_state(&self) -> OverlayHost {
        OverlayHost { handle: OverlayState::new() }
    }
}

impl State for OverlayHost {
    type Widget = Overlay;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let entries = self.handle.entries.borrow().clone();

        // The back button closes whatever is on top. A navigator below this
        // registers its own handler afterwards and so wins — but that one
        // asks the overlay first, so either way a dialog closes before a page
        // pops. This is what covers an app with no navigator at all.
        let handle = self.handle.clone();
        context.register_back_handler(move || handle.pop());

        // Nothing showing is the common case, and a `Stack` of one is still a
        // layout pass nobody needs.
        if entries.is_empty() {
            return Provider::new(self.handle.clone(), widget.child.clone()).into_widget();
        }

        let mut layers: Vec<Widget> = Vec::with_capacity(entries.len() + 1);
        layers.push(widget.child.clone());
        for entry in entries {
            let builder = entry.builder.clone();
            // Each entry is given the whole overlay to place itself in, and
            // nothing below it can be reached through it unless it lets the
            // pointer past.
            layers.push(OverlayLayer { child: Builder::new(move |cx| builder(cx)).into_widget() }.into_widget());
        }
        Provider::new(self.handle.clone(), Stack::new(layers).fit(StackFit::Expand)).into_widget()
    }
}

/// One entry, sized to the whole overlay.
///
/// It exists so an entry is laid out against the app's own size rather than
/// against whatever the child happened to be: a `Stack` sizes itself to its
/// non-positioned children, and a dialog should not be what decides how big
/// the app is.
struct OverlayLayer {
    child: Widget,
}

impl RenderObjectWidget for OverlayLayer {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderOverlayLayer { child: cx.build_child(0, &self.child), size: crate::geometry::Size::ZERO })
    }
}

struct RenderOverlayLayer {
    child: Box<dyn RenderObject>,
    size: crate::geometry::Size,
}

impl RenderObject for RenderOverlayLayer {
    fn layout(&mut self, constraints: crate::geometry::BoxConstraints) -> crate::geometry::Size {
        // Tight to what it was offered: the entry fills the app and places
        // itself inside that.
        let biggest = constraints.biggest();
        let size = crate::geometry::Size::new(
            if biggest.width.is_finite() { biggest.width } else { constraints.min_width },
            if biggest.height.is_finite() { biggest.height } else { constraints.min_height },
        );
        self.child.layout(crate::geometry::BoxConstraints::tight(size));
        self.size = size;
        size
    }

    fn size(&self) -> crate::geometry::Size {
        self.size
    }

    fn paint(&self, canvas: &mut crate::canvas::Canvas, offset: crate::geometry::Offset) {
        self.child.paint(canvas, offset);
    }

    fn hit_test(&self, position: crate::geometry::Offset, result: &mut crate::render::HitTestResult) -> bool {
        self.child.hit_test(position, result)
    }
}
