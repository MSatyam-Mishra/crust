//! Scrolling: SingleChildScrollView and ListView.

use std::cell::Cell;
use std::rc::Rc;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::framework::{
    BuildContext, ElementId, IntoWidget, RenderObjectWidget, State, StateContext, StatefulWidget, StatelessWidget,
    Widget,
};
use crate::geometry::{Axis, BoxConstraints, EdgeInsets, Offset, Rect, Size};
use crate::render::{HitTarget, HitTestResult, RenderObject};
use crate::widgets::basic::Padding;
use crate::widgets::layout::{CrossAxisAlignment, Flex, MainAxisSize};

/// A box in which a single widget can be scrolled (mouse wheel / touchpad).
pub struct SingleChildScrollView {
    child: Widget,
    scroll_direction: Axis,
    padding: Option<EdgeInsets>,
}

impl SingleChildScrollView {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        SingleChildScrollView { child: child.into_widget(), scroll_direction: Axis::Vertical, padding: None }
    }

    pub fn scroll_direction(mut self, axis: Axis) -> Self {
        self.scroll_direction = axis;
        self
    }

    pub fn padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = Some(padding);
        self
    }
}

pub struct ScrollState {
    offset: f32,
    max_extent: Rc<Cell<f32>>,
}

impl StatefulWidget for SingleChildScrollView {
    type State = ScrollState;
    fn create_state(&self) -> ScrollState {
        ScrollState { offset: 0.0, max_extent: Rc::new(Cell::new(0.0)) }
    }
}

impl State for ScrollState {
    type Widget = SingleChildScrollView;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let handle = context.state_handle();
        let max = self.max_extent.clone();
        let on_scroll = Rc::new(move |delta: f32| {
            let limit = max.get().max(0.0);
            handle.set_state(|s| s.offset = (s.offset + delta).clamp(0.0, limit));
        });
        let child = match widget.padding {
            Some(p) => Padding::new(p, widget.child.clone()).into_widget(),
            None => widget.child.clone(),
        };
        Viewport {
            axis: widget.scroll_direction,
            offset: self.offset,
            max_extent: self.max_extent.clone(),
            on_scroll,
            child,
        }
        .into_widget()
    }
}

struct Viewport {
    axis: Axis,
    offset: f32,
    max_extent: Rc<Cell<f32>>,
    on_scroll: Rc<dyn Fn(f32)>,
    child: Widget,
}

impl RenderObjectWidget for Viewport {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderViewport {
            id: cx.element_id(),
            axis: self.axis,
            offset: self.offset,
            max_extent: self.max_extent.clone(),
            on_scroll: self.on_scroll.clone(),
            child: cx.build_child(0, &self.child),
            size: Size::ZERO,
        })
    }
}

struct RenderViewport {
    id: ElementId,
    axis: Axis,
    offset: f32,
    max_extent: Rc<Cell<f32>>,
    on_scroll: Rc<dyn Fn(f32)>,
    child: Box<dyn RenderObject>,
    size: Size,
}

impl RenderViewport {
    fn scroll_offset(&self) -> Offset {
        let o = self.offset.min(self.max_extent.get()).max(0.0);
        match self.axis {
            Axis::Vertical => Offset::new(0.0, o),
            Axis::Horizontal => Offset::new(o, 0.0),
        }
    }
}

impl RenderObject for RenderViewport {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let child_c = match self.axis {
            Axis::Vertical => BoxConstraints::new(c.min_width, c.max_width, 0.0, f32::INFINITY),
            Axis::Horizontal => BoxConstraints::new(0.0, f32::INFINITY, c.min_height, c.max_height),
        };
        let cs = self.child.layout(child_c);
        self.size = c.constrain(cs);
        let max = match self.axis {
            Axis::Vertical => cs.height - self.size.height,
            Axis::Horizontal => cs.width - self.size.width,
        };
        self.max_extent.set(max.max(0.0));
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let viewport = Rect::from_offset_size(offset, self.size);
        canvas.push_clip(viewport);
        self.child.paint(canvas, offset - self.scroll_offset());
        canvas.pop_clip();

        // Scrollbar thumb.
        let max = self.max_extent.get();
        if max > 0.5 {
            let (view, content) = match self.axis {
                Axis::Vertical => (self.size.height, self.size.height + max),
                Axis::Horizontal => (self.size.width, self.size.width + max),
            };
            let thumb = (view * view / content).max(24.0);
            let pos = (self.offset.min(max) / max) * (view - thumb);
            let rect = match self.axis {
                Axis::Vertical => Rect::from_ltwh(viewport.right() - 6.0, viewport.top + pos, 4.0, thumb),
                Axis::Horizontal => Rect::from_ltwh(viewport.left + pos, viewport.bottom() - 6.0, thumb, 4.0),
            };
            canvas.draw_rrect(rect, 2.0, Color(0x55000000));
        }
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if !self.size.contains(position) {
            return false;
        }
        self.child.hit_test(position + self.scroll_offset(), result);
        result.add(self.id, HitTarget::Scroll(self.axis, self.on_scroll.clone()));
        true
    }
}

/// A scrollable list of widgets.
pub struct ListView {
    children: ListChildren,
    padding: Option<EdgeInsets>,
    scroll_direction: Axis,
}

type IndexedWidgetBuilder = Rc<dyn Fn(&mut BuildContext, usize) -> Widget>;

enum ListChildren {
    Fixed(Vec<Widget>),
    Builder(usize, IndexedWidgetBuilder),
}

impl ListView {
    pub fn new(children: Vec<Widget>) -> Self {
        ListView { children: ListChildren::Fixed(children), padding: None, scroll_direction: Axis::Vertical }
    }

    /// Builds `item_count` children on demand: `ListView::builder(n, |context, index| ...)`.
    pub fn builder<F, W, M>(item_count: usize, item_builder: F) -> Self
    where
        F: Fn(&mut BuildContext, usize) -> W + 'static,
        W: IntoWidget<M>,
    {
        ListView {
            children: ListChildren::Builder(item_count, Rc::new(move |cx, i| item_builder(cx, i).into_widget())),
            padding: None,
            scroll_direction: Axis::Vertical,
        }
    }

    pub fn padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = Some(padding);
        self
    }

    pub fn scroll_direction(mut self, axis: Axis) -> Self {
        self.scroll_direction = axis;
        self
    }
}

impl StatelessWidget for ListView {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let children = match &self.children {
            ListChildren::Fixed(c) => c.clone(),
            ListChildren::Builder(n, b) => (0..*n).map(|i| b(context, i)).collect(),
        };
        let list = Flex::new(self.scroll_direction, children)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min);
        let mut view = SingleChildScrollView::new(list).scroll_direction(self.scroll_direction);
        if let Some(p) = self.padding {
            view = view.padding(p);
        }
        view.into_widget()
    }
}
