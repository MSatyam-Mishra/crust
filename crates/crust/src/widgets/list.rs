//! A virtualized [`ListView`]: only the items that can be seen are built.
//!
//! A `ListView::builder` over a million rows costs the same as one over twenty,
//! because each frame builds, lays out and paints only the window of items
//! inside the viewport (plus a small cache on either side, like Flutter's
//! `cacheExtent`).
//!
//! Item extents are learned as items are laid out; until an item has been seen
//! once, the list assumes it is the average of the ones already measured, so
//! the scrollbar and the total scrollable extent converge as you scroll.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::framework::{
    mark_needs_build, BuildContext, ElementId, IntoWidget, MediaQuery, RenderObjectWidget, State, StateContext,
    StatefulWidget, Widget,
};
use crate::geometry::{Axis, BoxConstraints, EdgeInsets, Offset, Rect, Size};
use crate::widgets::scroll_controller::ScrollController;
use crate::render::{HitTarget, HitTestResult, RenderObject};
use crate::widgets::viewport::ExtentCache;

type IndexedWidgetBuilder = Rc<dyn Fn(&mut BuildContext, usize) -> Widget>;

/// How far beyond the visible area items are still built, in logical pixels.
/// Flutter calls this `cacheExtent`.
const DEFAULT_CACHE_EXTENT: f32 = 250.0;

#[derive(Clone)]
enum ListChildren {
    Fixed(Rc<Vec<Widget>>),
    Builder(IndexedWidgetBuilder),
}

/// A scrollable list of widgets.
///
/// `ListView::new(children)` takes a fixed list; `ListView::builder(n, f)`
/// builds items on demand and is the one to reach for with long lists.
pub struct ListView {
    children: ListChildren,
    item_count: usize,
    item_extent: Option<f32>,
    padding: Option<EdgeInsets>,
    scroll_direction: Axis,
    cache_extent: f32,
    /// A value that, when it changes, invalidates the measured item extents.
    /// Used by `separated` and by callers whose items change shape.
    shrink_wrap: bool,
    /// Where the list is, when the app wants to know or to move it.
    controller: Option<ScrollController>,
}

impl ListView {
    pub fn new(children: Vec<Widget>) -> Self {
        let item_count = children.len();
        ListView {
            children: ListChildren::Fixed(Rc::new(children)),
            item_count,
            item_extent: None,
            padding: None,
            scroll_direction: Axis::Vertical,
            cache_extent: DEFAULT_CACHE_EXTENT,
            shrink_wrap: false,
            controller: None,
        }
    }

    /// Attaches a [`ScrollController`], so the app can see where the list is
    /// and move it — Flutter's `ListView(controller: ...)`.
    pub fn controller(mut self, controller: ScrollController) -> Self {
        self.controller = Some(controller);
        self
    }

    /// Builds `item_count` children on demand: `ListView::builder(n, |context, index| ...)`.
    ///
    /// Only the items inside the viewport are ever built, so `item_count` may
    /// be arbitrarily large.
    pub fn builder<F, W, M>(item_count: usize, item_builder: F) -> Self
    where
        F: Fn(&mut BuildContext, usize) -> W + 'static,
        W: IntoWidget<M>,
    {
        ListView {
            children: ListChildren::Builder(Rc::new(move |cx, i| item_builder(cx, i).into_widget())),
            item_count,
            item_extent: None,
            padding: None,
            scroll_direction: Axis::Vertical,
            cache_extent: DEFAULT_CACHE_EXTENT,
            shrink_wrap: false,
            controller: None,
        }
    }

    /// Builds `count` items with a separator between each pair —
    /// `ListView::separated(n, item, separator)`. The list holds `2n - 1` rows.
    pub fn separated<F, S, W, V, M, N>(item_count: usize, item_builder: F, separator_builder: S) -> Self
    where
        F: Fn(&mut BuildContext, usize) -> W + 'static,
        S: Fn(&mut BuildContext, usize) -> V + 'static,
        W: IntoWidget<M>,
        V: IntoWidget<N>,
    {
        let rows = item_count.saturating_mul(2).saturating_sub(if item_count == 0 { 0 } else { 1 });
        ListView::builder(rows, move |cx, i| {
            if i % 2 == 0 {
                item_builder(cx, i / 2).into_widget()
            } else {
                separator_builder(cx, i / 2).into_widget()
            }
        })
    }

    /// Every item has exactly this extent along the scroll axis. This skips
    /// measuring entirely, so the scroll extent is exact from the first frame.
    pub fn item_extent(mut self, extent: f32) -> Self {
        self.item_extent = Some(extent);
        self
    }

    pub fn padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = Some(padding);
        self
    }

    pub fn scroll_direction(mut self, axis: Axis) -> Self {
        self.scroll_direction = axis;
        self
    }

    /// How far outside the viewport items are kept built (Flutter's `cacheExtent`).
    pub fn cache_extent(mut self, extent: f32) -> Self {
        self.cache_extent = extent.max(0.0);
        self
    }

    /// Sizes the list to its content instead of filling the viewport. Only
    /// useful for short lists: it measures every item, so it is not virtualized.
    pub fn shrink_wrap(mut self, shrink: bool) -> Self {
        self.shrink_wrap = shrink;
        self
    }

    fn build_item(&self, cx: &mut BuildContext, index: usize) -> Widget {
        match &self.children {
            ListChildren::Fixed(list) => list[index].clone(),
            ListChildren::Builder(f) => f(cx, index),
        }
    }
}

/// The scroll position and measurements of a [`ListView`].
pub struct ListViewState {
    offset: Rc<Cell<f32>>,
    /// The controller's position cell, once one is attached.
    shared_offset: RefCell<Option<Rc<Cell<f32>>>>,
    /// Shared with the render object, which fills it in during layout.
    extents: Rc<RefCell<ExtentCache>>,
    /// The viewport's extent along the scroll axis, from the previous layout.
    viewport: Rc<Cell<f32>>,
    /// Item count the extent cache was last sized for.
    counted: Cell<usize>,
}

impl StatefulWidget for ListView {
    type State = ListViewState;
    fn create_state(&self) -> ListViewState {
        ListViewState {
            offset: Rc::new(Cell::new(0.0)),
            shared_offset: RefCell::new(None),
            extents: Rc::new(RefCell::new(ExtentCache::new())),
            viewport: Rc::new(Cell::new(0.0)),
            counted: Cell::new(0),
        }
    }
}

impl ListViewState {
    /// Starts using the controller's position cell instead of its own, so both
    /// sides see one number.
    fn adopt(&self, shared: Rc<Cell<f32>>) {
        self.shared_offset.replace(Some(shared));
    }

    /// Where this list is: the controller's cell once one is attached.
    fn position(&self) -> Rc<Cell<f32>> {
        match self.shared_offset.borrow().clone() {
            Some(shared) => shared,
            None => self.offset.clone(),
        }
    }
}

impl State for ListViewState {
    type Widget = ListView;

    fn did_update_widget(&mut self, widget: &ListView, old: &ListView) {
        // A different number of items invalidates nothing that was measured,
        // but a different item builder does: the old sizes belong to old items.
        if widget.item_count != old.item_count {
            self.extents.borrow_mut().resize(widget.item_count);
        }
        if widget.item_extent != old.item_extent {
            let mut cache = self.extents.borrow_mut();
            cache.clear();
            cache.set_fixed(widget.item_extent);
        }
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let padding = widget.padding.unwrap_or(EdgeInsets::ZERO);
        let axis = widget.scroll_direction;

        // A controller keeps the position, so the app and the list are looking
        // at the same number rather than copies of it.
        if let Some(controller) = &widget.controller {
            let shared = controller.position();
            // Adopted once: after that the controller's cell *is* the position,
            // and copying into it would undo whatever moved it.
            if !Rc::ptr_eq(&self.position(), &shared) {
                shared.set(self.position().get());
                self.adopt(shared.clone());
            }
            let handle = context.state_handle();
            controller.attach(Rc::new(move || handle.set_state(|_| {})));
            let total = self.extents.borrow_mut().total();
            controller.set_metrics(total - self.viewport.get(), self.viewport.get());
        }

        if self.counted.get() != widget.item_count {
            self.extents.borrow_mut().resize(widget.item_count);
            self.counted.set(widget.item_count);
        }
        self.extents.borrow_mut().set_fixed(widget.item_extent);

        // The viewport extent comes from the previous layout. On the very first
        // frame there is none, so the screen is used as an upper bound — that
        // over-builds by at most one screen, and the next frame corrects it.
        let screen = match axis {
            Axis::Vertical => MediaQuery::size_of(context).height,
            Axis::Horizontal => MediaQuery::size_of(context).width,
        };
        let viewport = if self.viewport.get() > 0.0 { self.viewport.get() } else { screen };

        let (first, children, leading) = if widget.item_count == 0 {
            (0, Vec::new(), 0.0)
        } else if widget.shrink_wrap {
            // Not virtualized: the caller asked for the list's natural size.
            let all: Vec<Widget> = (0..widget.item_count).map(|i| widget.build_item(context, i)).collect();
            (0, all, 0.0)
        } else {
            let mut cache = self.extents.borrow_mut();
            let position = self.position();
            let start = (position.get() - widget.cache_extent).max(0.0);
            let end = position.get() + viewport + widget.cache_extent;
            let first = cache.index_at(start);
            let last = cache.index_at(end);
            let leading = cache.offset_of(first);
            drop(cache);
            let last = last.min(widget.item_count - 1);
            let children: Vec<Widget> = (first..=last).map(|i| widget.build_item(context, i)).collect();
            (first, children, leading)
        };

        let offset = self.position();
        let extents = self.extents.clone();
        let viewport_cell = self.viewport.clone();
        let handle = context.state_handle();
        let scroll_extents = self.extents.clone();
        let scroll_viewport = self.viewport.clone();
        let scroll_offset = self.position();
        let scrolled = widget.controller.clone();
        let on_scroll = Rc::new(move |delta: f32| {
            let max = (scroll_extents.borrow_mut().total() - scroll_viewport.get()).max(0.0);
            let next = (scroll_offset.get() + delta).clamp(0.0, max);
            if next != scroll_offset.get() {
                scroll_offset.set(next);
                // The window of visible items moved, so rebuild.
                handle.set_state(|_| {});
                if let Some(controller) = &scrolled {
                    controller.set_metrics(max, scroll_viewport.get());
                    controller.report_offset();
                }
            }
        });

        ListViewport {
            axis,
            first,
            leading,
            offset,
            extents,
            viewport: viewport_cell,
            padding,
            children,
            shrink_wrap: widget.shrink_wrap,
            on_scroll,
        }
        .into_widget()
    }
}

/// The render widget for a virtualized list. Not public: `ListView` builds it.
struct ListViewport {
    axis: Axis,
    /// Index of the first built child.
    first: usize,
    /// Distance from the start of the list to the first built child.
    leading: f32,
    offset: Rc<Cell<f32>>,
    extents: Rc<RefCell<ExtentCache>>,
    viewport: Rc<Cell<f32>>,
    padding: EdgeInsets,
    children: Vec<Widget>,
    shrink_wrap: bool,
    on_scroll: Rc<dyn Fn(f32)>,
}

impl RenderObjectWidget for ListViewport {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderListViewport {
            id: cx.element_id(),
            axis: self.axis,
            first: self.first,
            leading: self.leading,
            offset: self.offset.clone(),
            extents: self.extents.clone(),
            viewport: self.viewport.clone(),
            padding: self.padding,
            children: cx.build_children(&self.children),
            child_offsets: Vec::new(),
            shrink_wrap: self.shrink_wrap,
            on_scroll: self.on_scroll.clone(),
            size: Size::ZERO,
            content_extent: 0.0,
        })
    }
}

struct RenderListViewport {
    id: ElementId,
    axis: Axis,
    first: usize,
    leading: f32,
    offset: Rc<Cell<f32>>,
    extents: Rc<RefCell<ExtentCache>>,
    viewport: Rc<Cell<f32>>,
    padding: EdgeInsets,
    children: Vec<Box<dyn RenderObject>>,
    /// Where each built child sits, in content coordinates.
    child_offsets: Vec<f32>,
    shrink_wrap: bool,
    on_scroll: Rc<dyn Fn(f32)>,
    size: Size,
    content_extent: f32,
}

impl RenderListViewport {
    /// Extent of the viewport along the scroll axis, inside the padding.
    fn main_extent(&self) -> f32 {
        match self.axis {
            Axis::Vertical => self.size.height - self.padding.top - self.padding.bottom,
            Axis::Horizontal => self.size.width - self.padding.left - self.padding.right,
        }
    }

    fn max_scroll(&self) -> f32 {
        (self.content_extent - self.main_extent()).max(0.0)
    }

    /// Where the scrollbar is, for a viewport at `viewport`. The bar runs
    /// inside the list's padding, the way the content does.
    fn scrollbar(&self, viewport: Rect) -> Option<(Rect, Rect)> {
        let track = viewport.deflate_insets(self.padding);
        let view = self.main_extent();
        crate::widgets::scroll::scrollbar_geometry(
            self.axis,
            track,
            view,
            self.content_extent.max(view),
            self.scroll(),
            self.max_scroll(),
        )
    }

    /// The scroll offset, clamped to what the content actually allows.
    fn scroll(&self) -> f32 {
        self.offset.get().clamp(0.0, self.max_scroll())
    }

    /// Where the child at `i` of the built window goes, in viewport coordinates.
    fn child_origin(&self, i: usize) -> Offset {
        let along = self.child_offsets.get(i).copied().unwrap_or(0.0) - self.scroll();
        match self.axis {
            Axis::Vertical => Offset::new(self.padding.left, self.padding.top + along),
            Axis::Horizontal => Offset::new(self.padding.left + along, self.padding.top),
        }
    }
}

impl RenderObject for RenderListViewport {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        // Children are tight across the scroll axis and unbounded along it.
        let cross_max = match self.axis {
            Axis::Vertical => (c.max_width - self.padding.left - self.padding.right).max(0.0),
            Axis::Horizontal => (c.max_height - self.padding.top - self.padding.bottom).max(0.0),
        };
        let child_constraints = match self.axis {
            Axis::Vertical => BoxConstraints::new(cross_max, cross_max, 0.0, f32::INFINITY),
            Axis::Horizontal => BoxConstraints::new(0.0, f32::INFINITY, cross_max, cross_max),
        };

        let mut measured_changed = false;
        let mut running = self.leading;
        self.child_offsets.clear();
        self.child_offsets.reserve(self.children.len());
        for (i, child) in self.children.iter_mut().enumerate() {
            let size = child.layout(child_constraints);
            let extent = match self.axis {
                Axis::Vertical => size.height,
                Axis::Horizontal => size.width,
            };
            self.child_offsets.push(running);
            running += extent;
            measured_changed |= self.extents.borrow_mut().set(self.first + i, extent);
        }

        self.content_extent = self.extents.borrow_mut().total();

        self.size = if self.shrink_wrap {
            let content = running - self.leading;
            match self.axis {
                Axis::Vertical => c.constrain(Size::new(c.max_width, content + self.padding.top + self.padding.bottom)),
                Axis::Horizontal => {
                    c.constrain(Size::new(content + self.padding.left + self.padding.right, c.max_height))
                }
            }
        } else {
            c.constrain(c.biggest())
        };

        // Tell the next build how much room there is, and rebuild if either the
        // viewport or a measurement moved the window of visible items.
        let extent = self.main_extent();
        if (self.viewport.get() - extent).abs() > 0.5 {
            self.viewport.set(extent);
            mark_needs_build();
        } else if measured_changed {
            mark_needs_build();
        }
        // Scrolling past the (now better known) end snaps back.
        let clamped = self.scroll();
        if (self.offset.get() - clamped).abs() > 0.01 {
            self.offset.set(clamped);
            mark_needs_build();
        }
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let viewport = Rect::from_offset_size(offset, self.size);
        canvas.push_clip(viewport);
        for (i, child) in self.children.iter().enumerate() {
            let origin = offset + self.child_origin(i);
            // Items in the cache region are built but off screen; skip painting.
            let bounds = Rect::from_offset_size(origin, child.size());
            if bounds.bottom() >= viewport.top
                && bounds.top <= viewport.bottom()
                && bounds.right() >= viewport.left
                && bounds.left <= viewport.right()
            {
                child.paint(canvas, origin);
            }
        }
        canvas.pop_clip();

        if let Some((_, thumb)) = self.scrollbar(viewport) {
            canvas.draw_rrect(thumb, 2.0, Color(0x5500_0000));
        }
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if !self.size.contains(position) {
            return false;
        }
        // The bar is offered before the rows, so a press on it takes hold of
        // the thumb rather than landing on the row behind it.
        if let Some((bar, thumb)) = self.scrollbar(Rect::from_offset_size(Offset::ZERO, self.size)) {
            result.add(
                self.id,
                HitTarget::ScrollBar(
                    position,
                    Rc::new(crate::render::ScrollBar {
                        axis: self.axis,
                        bar,
                        thumb,
                        max_scroll: self.max_scroll(),
                        offset: self.scroll(),
                        scroll_by: self.on_scroll.clone(),
                    }),
                ),
            );
        }
        for (i, child) in self.children.iter().enumerate().rev() {
            let local = position - self.child_origin(i);
            if child.size().contains(local) && child.hit_test(local, result) {
                break;
            }
        }
        result.add(self.id, HitTarget::Scroll(self.axis, self.on_scroll.clone()));
        true
    }
}
