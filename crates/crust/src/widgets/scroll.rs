//! Scrolling: SingleChildScrollView and ListView.

use std::cell::Cell;
use std::rc::Rc;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::framework::{
    BuildContext, ElementId, IntoWidget, RenderObjectWidget, State, StateContext, StatefulWidget, Widget,
};
use crate::geometry::{Axis, BoxConstraints, EdgeInsets, Offset, Rect, Size};
use crate::render::{HitTarget, HitTestResult, RenderObject};
use crate::widgets::basic::Padding;

/// How wide the thumb is drawn, in logical pixels.
pub(crate) const THUMB_THICKNESS: f32 = 4.0;
/// How wide a strip of the edge the pointer can grab. Wider than the thumb is
/// drawn: a four-pixel target is one nobody can hit.
pub(crate) const BAR_THICKNESS: f32 = 14.0;
/// The shortest a thumb gets, however long the content is.
const MIN_THUMB: f32 = 24.0;

/// Where a scrollbar's thumb and the strip it runs in are, for a viewport of
/// `view` pixels showing `content` pixels, scrolled to `offset`.
///
/// `track` is the viewport, less whatever padding the content sits in, so the
/// thumb runs the length the content actually scrolls through. `None` when
/// there is nothing to scroll.
pub(crate) fn scrollbar_geometry(axis: Axis, track: Rect, view: f32, content: f32, offset: f32, max: f32) -> Option<(Rect, Rect)> {
    if max <= 0.5 {
        return None;
    }
    let content = content.max(view);
    let thumb_len = (view * view / content).max(MIN_THUMB).min(view);
    let along = (offset.clamp(0.0, max) / max) * (view - thumb_len);
    Some(match axis {
        Axis::Vertical => (
            Rect::from_ltwh(track.right() - BAR_THICKNESS, track.top, BAR_THICKNESS, track.height),
            Rect::from_ltwh(track.right() - 6.0, track.top + along, THUMB_THICKNESS, thumb_len),
        ),
        Axis::Horizontal => (
            Rect::from_ltwh(track.left, track.bottom() - BAR_THICKNESS, track.width, BAR_THICKNESS),
            Rect::from_ltwh(track.left + along, track.bottom() - 6.0, thumb_len, THUMB_THICKNESS),
        ),
    })
}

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
    /// Where the scrollbar is, for a viewport at `viewport`.
    fn scrollbar(&self, viewport: Rect) -> Option<(Rect, Rect)> {
        let max = self.max_extent.get();
        let view = match self.axis {
            Axis::Vertical => self.size.height,
            Axis::Horizontal => self.size.width,
        };
        scrollbar_geometry(self.axis, viewport, view, view + max, self.offset, max)
    }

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
        if let Some((_, thumb)) = self.scrollbar(viewport) {
            canvas.draw_rrect(thumb, 2.0, Color(0x55000000));
        }
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if !self.size.contains(position) {
            return false;
        }
        // The bar is offered before the content, so a press on it takes hold
        // of the thumb rather than landing on whatever is behind it.
        if let Some((bar, thumb)) = self.scrollbar(Rect::from_offset_size(Offset::ZERO, self.size)) {
            result.add(
                self.id,
                HitTarget::ScrollBar(
                    position,
                    Rc::new(crate::render::ScrollBar {
                        axis: self.axis,
                        bar,
                        thumb,
                        max_scroll: self.max_extent.get(),
                        offset: self.offset,
                        scroll_by: self.on_scroll.clone(),
                    }),
                ),
            );
        }
        self.child.hit_test(position + self.scroll_offset(), result);
        result.add(self.id, HitTarget::Scroll(self.axis, self.on_scroll.clone()));
        true
    }
}
